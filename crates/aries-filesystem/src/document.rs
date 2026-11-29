use std::path::{Path, PathBuf};

use headmatter::Kind;
use serde::Serialize;
use serde::de::DeserializeOwned;
use thiserror::Error;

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

    pub async fn read(file_path: impl AsRef<Path>) -> Result<Self, DocumentError>
    where
        F: DeserializeOwned,
    {
        let location = file_path.as_ref().to_path_buf();
        let document = headmatter::read::<F>(&location)
            .await
            .map_err(|err| DocumentError::new(&location, err))?;
        let (frontmatter, body) = document.into_parts();

        Ok(Self::new(location, frontmatter, body))
    }

    pub fn parse(location: impl AsRef<Path>, content: &str) -> Result<Self, DocumentError>
    where
        F: DeserializeOwned,
    {
        let location = location.as_ref().to_path_buf();
        let (frontmatter, body) =
            headmatter::parse::<F>(content).map_err(|err| DocumentError::new(&location, err))?;

        Ok(Self::new(location, frontmatter, body))
    }

    pub async fn write(&self) -> Result<(), DocumentError>
    where
        F: Serialize,
    {
        headmatter::write(&self.location, Kind::Yaml, &self.frontmatter, &self.body)
            .await
            .map_err(|err| DocumentError::new(&self.location, err))
    }
}

#[derive(Debug, Error)]
#[error("{}: {source}", .file_path.display())]
pub struct DocumentError {
    pub file_path: PathBuf,
    pub source: headmatter::Error,
}

impl DocumentError {
    pub fn new(file_path: impl AsRef<Path>, source: headmatter::Error) -> Self {
        let file_path = file_path.as_ref().to_path_buf();
        Self { file_path, source }
    }
}
