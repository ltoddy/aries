use std::io;
use std::path::PathBuf;

use headmatter::{Kind, split};
use serde::Serialize;
use serde::de::DeserializeOwned;
use thiserror::Error;

const DELIMITER: &str = "---";

#[derive(Clone, Debug)]
pub struct FrontmatterDocument<F> {
    pub location: PathBuf,
    pub frontmatter: F,
    pub body: String,
}

impl<F> FrontmatterDocument<F> {
    pub fn new(location: impl Into<PathBuf>, frontmatter: F, body: impl Into<String>) -> Self {
        let location = location.into();
        let body = body.into();

        Self { location, frontmatter, body }
    }

    pub async fn read(file_path: impl Into<PathBuf>) -> Result<Self, DocumentError>
    where
        F: DeserializeOwned,
    {
        let location = file_path.into();
        let content = tokio::fs::read_to_string(&location)
            .await
            .map_err(|err| DocumentError::io(&location, err))?;

        Self::parse(location, &content)
    }

    pub fn parse(location: impl Into<PathBuf>, content: &str) -> Result<Self, DocumentError>
    where
        F: DeserializeOwned,
    {
        let location = location.into();
        let matter = split(content).map_err(|err| DocumentError::parse(&location, err))?;

        if matter.kind() != Some(Kind::Yaml) {
            return Err(DocumentError::missing_frontmatter(&location));
        }

        let frontmatter = matter.yaml::<F>().map_err(|err| DocumentError::yaml(&location, err))?;

        Ok(Self::new(location, frontmatter, matter.body()))
    }

    pub async fn write(&self) -> Result<(), DocumentError>
    where
        F: Serialize,
    {
        let mut frontmatter =
            yaml_serde::to_string(&self.frontmatter).map_err(DocumentError::yaml_serialize)?;
        if !frontmatter.ends_with('\n') {
            frontmatter.push('\n');
        }

        let content = [DELIMITER, "\n", &frontmatter, DELIMITER, "\n", &self.body].concat();
        tokio::fs::write(&self.location, content)
            .await
            .map_err(|err| DocumentError::io(&self.location, err))?;
        Ok(())
    }
}

#[derive(Debug, Error)]
pub enum DocumentError {
    #[error("{}: {err}", .file_path.display())]
    Io {
        file_path: PathBuf,
        #[source]
        err: io::Error,
    },
    #[error("{}: {err}", .file_path.display())]
    Parse {
        file_path: PathBuf,
        #[source]
        err: headmatter::Error,
    },
    #[error("{}: invalid YAML frontmatter — {err}", .file_path.display())]
    Yaml {
        file_path: PathBuf,
        #[source]
        err: yaml_serde::Error,
    },
    #[error("failed to serialize frontmatter to YAML: {0}")]
    YamlSerialize(#[source] yaml_serde::Error),
    #[error("{}: missing YAML frontmatter — expected content wrapped in '---' delimiters", .file_path.display())]
    MissingFrontmatter { file_path: PathBuf },
}

impl DocumentError {
    pub fn io(file_path: impl Into<PathBuf>, err: io::Error) -> Self {
        let file_path = file_path.into();
        Self::Io { file_path, err }
    }

    pub fn parse(file_path: impl Into<PathBuf>, err: headmatter::Error) -> Self {
        let file_path = file_path.into();
        Self::Parse { file_path, err }
    }

    pub fn yaml(file_path: impl Into<PathBuf>, err: yaml_serde::Error) -> Self {
        let file_path = file_path.into();
        Self::Yaml { file_path, err }
    }

    pub fn yaml_serialize(err: yaml_serde::Error) -> Self {
        Self::YamlSerialize(err)
    }

    pub fn missing_frontmatter(file_path: impl Into<PathBuf>) -> Self {
        let file_path = file_path.into();
        Self::MissingFrontmatter { file_path }
    }
}
