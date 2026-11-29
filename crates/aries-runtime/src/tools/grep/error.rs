use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum GrepError {
    #[error("invalid regex pattern {pattern:?}: {source}")]
    Regex { pattern: String, source: grep_regex::Error },

    #[error("invalid glob {pattern:?}: {source}")]
    Glob { pattern: String, source: ignore::Error },

    #[error("failed to search {}: {source}", path.display())]
    Search { path: PathBuf, source: std::io::Error },

    #[error("failed to read modification time for {}", path.display())]
    Modified { path: PathBuf },

    #[error("failed to walk search directory: {0}")]
    Walk(#[from] ignore::Error),

    #[error("search task failed: {0}")]
    Task(#[from] tokio::task::JoinError),
}

impl GrepError {
    pub fn regex(pattern: impl Into<String>, source: grep_regex::Error) -> Self {
        Self::Regex { pattern: pattern.into(), source }
    }

    pub fn glob(pattern: impl Into<String>, source: ignore::Error) -> Self {
        Self::Glob { pattern: pattern.into(), source }
    }

    pub fn search(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Search { path: path.into(), source }
    }

    pub fn modified(path: impl Into<PathBuf>) -> Self {
        Self::Modified { path: path.into() }
    }

    pub fn walk(source: ignore::Error) -> Self {
        Self::Walk(source)
    }

    pub fn task(source: tokio::task::JoinError) -> Self {
        Self::Task(source)
    }
}
