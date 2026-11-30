#[cfg(test)]
mod tests;

use std::fmt::{Display, Formatter};
use std::io;
use std::path::{Path, PathBuf};

use itertools::Itertools;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug)]
pub struct MemoryStore {
    dir: PathBuf,
}

impl MemoryStore {
    const MANIFEST_FILENAME: &str = "MEMORY.md";

    pub async fn new(dir: impl Into<PathBuf>) -> Self {
        let dir: PathBuf = dir.into();
        _ = tokio::fs::create_dir_all(&dir).await;

        Self { dir }
    }

    pub async fn read_memory(&self, file_name: impl AsRef<str>) -> Option<String> {
        let file_name = file_name.as_ref();
        let file_path = self.dir.join(file_name);

        headmatter::read::<MemoryFrontmatter>(file_path)
            .await
            .ok()
            .map(|document| document.body().trim().to_owned())
    }

    pub async fn read_manifest(&self) -> io::Result<Option<String>> {
        let file_path = self.dir.join(Self::MANIFEST_FILENAME);

        match tokio::fs::read_to_string(&file_path).await.map(|content| content.trim().to_owned()) {
            Ok(content) if content.is_empty() => Ok(None),
            Ok(content) => Ok(Some(content.lines().filter(|l| !l.trim().is_empty()).join("\n"))),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(err),
        }
    }

    pub async fn scan(&self) -> Vec<Memory> {
        let Ok(mut entries) = tokio::fs::read_dir(&self.dir).await else { return vec![] };

        let mut memories = vec![];
        while let Ok(Some(entry)) = entries.next_entry().await {
            let path = entry.path();

            let Some(file_name) = path.file_name() else {
                continue;
            };
            let file_name = file_name.to_string_lossy().into_owned();
            if file_name == Self::MANIFEST_FILENAME {
                continue;
            }
            if !file_name.ends_with(".md") {
                continue;
            }

            if let Ok(document) = headmatter::read::<MemoryFrontmatter>(&path).await {
                let (location, frontmatter, body) = document.into_parts();
                memories.push(Memory::new(location, file_name, frontmatter, body))
            }
        }

        memories
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }
}

#[derive(Clone, Debug)]
pub struct Memory {
    pub location: PathBuf,
    pub file_name: String,
    pub frontmatter: MemoryFrontmatter,
    pub body: String,
}

impl Memory {
    pub fn new(
        location: impl Into<PathBuf>,
        file_name: impl Into<String>,
        frontmatter: MemoryFrontmatter,
        body: impl Into<String>,
    ) -> Self {
        let location = location.into();
        let file_name = file_name.into();
        let body = body.into();

        Self { location, file_name, frontmatter, body }
    }

    pub fn to_retriever_line(&self) -> String {
        format!(
            "- [{}] ({}) — {}",
            self.file_name, self.frontmatter.memory_type, self.frontmatter.description
        )
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct MemoryFrontmatter {
    pub name: String,
    pub description: String,
    #[serde(rename = "type")]
    pub memory_type: MemoryType,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, JsonSchema, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryType {
    User,
    Feedback,
    Project,
    Reference,
}

impl Display for MemoryType {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            MemoryType::User => "user".fmt(f),
            MemoryType::Feedback => "feedback".fmt(f),
            MemoryType::Project => "project".fmt(f),
            MemoryType::Reference => "reference".fmt(f),
        }
    }
}
