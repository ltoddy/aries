use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum GlobError {
    #[error("invalid glob pattern {pattern:?}: {source}")]
    Pattern { pattern: String, source: globset::Error },

    #[error("failed to build glob matcher for pattern {pattern:?}: {source}")]
    GlobSet { pattern: String, source: globset::Error },

    #[error(
        "the pattern {pattern:?} contains a path-separation character and can not match any file name; set full_path to true and prefix the pattern with **/ to match the whole path"
    )]
    PatternIsPath { pattern: String },

    #[error(
        "the pattern {pattern:?} only matches entries with a leading dot, but hidden entries are filtered by default; set hidden to true to include them"
    )]
    HiddenPattern { pattern: String },

    #[error("the search directory {} is not a directory", path.display())]
    NotADirectory { path: PathBuf },

    #[error("glob task failed: {0}")]
    Task(#[from] tokio::task::JoinError),
}

impl GlobError {
    pub fn pattern(pattern: impl Into<String>, source: globset::Error) -> GlobError {
        let pattern = pattern.into();

        Self::Pattern { pattern, source }
    }

    pub fn glob_set(pattern: impl Into<String>, source: globset::Error) -> GlobError {
        let pattern = pattern.into();

        Self::GlobSet { pattern, source }
    }

    pub fn pattern_is_path(pattern: impl Into<String>) -> GlobError {
        let pattern = pattern.into();

        Self::PatternIsPath { pattern }
    }

    pub fn hidden_pattern(pattern: impl Into<String>) -> GlobError {
        let pattern = pattern.into();

        Self::HiddenPattern { pattern }
    }

    pub fn not_a_directory(path: impl Into<PathBuf>) -> GlobError {
        let path = path.into();

        Self::NotADirectory { path }
    }

    pub fn task(source: tokio::task::JoinError) -> GlobError {
        Self::Task(source)
    }
}
