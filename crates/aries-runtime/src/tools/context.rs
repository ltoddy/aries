use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use aries_communicate::Notifier;
use thiserror::Error;
use tokio::fs;

use crate::tools::read_state::SharedReadState;
use crate::tools::task::TaskRegistry;

#[derive(Clone)]
pub struct ToolContext {
    cwd: PathBuf,
    pub task: TaskRegistry,
    read_state: SharedReadState,
}

impl std::fmt::Debug for ToolContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ToolContext")
            .field("cwd", &self.cwd)
            .field("task", &self.task)
            .field("read_state", &self.read_state)
            .finish()
    }
}

#[derive(Debug, Error)]
pub enum GuardWriteError {
    #[error("file has not been read yet. read it first before writing to it")]
    NotRead,

    #[error(
        "file has been modified since read, either by the user or by a linter. read it again before attempting to write it"
    )]
    ModifiedSinceRead,

    #[error("failed to read modification time for {path}: {source}")]
    ReadModified { path: PathBuf, source: std::io::Error },

    #[error("invalid modification time for {path}: {source}")]
    InvalidModifiedTime { path: PathBuf, source: std::time::SystemTimeError },
}

impl GuardWriteError {
    pub fn not_read() -> Self {
        Self::NotRead
    }

    pub fn modified_since_read() -> Self {
        Self::ModifiedSinceRead
    }

    pub fn read_modified(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::ReadModified { path: path.into(), source }
    }

    pub fn invalid_modified_time(
        path: impl Into<PathBuf>,
        source: std::time::SystemTimeError,
    ) -> Self {
        Self::InvalidModifiedTime { path: path.into(), source }
    }
}

impl ToolContext {
    pub fn new(notifier: Notifier, cwd: impl Into<PathBuf>) -> Self {
        let task = TaskRegistry::new(notifier);
        let read_state = SharedReadState::new();
        let cwd = cwd.into();

        Self { cwd, task, read_state }
    }

    pub fn cwd(&self) -> PathBuf {
        self.cwd.clone()
    }

    pub async fn on_file_read(&self, file_path: impl AsRef<Path>) {
        let file_path = file_path.as_ref();

        let Ok(modified) = Self::modified_at(file_path).await else { return };

        let file_path = fs::canonicalize(file_path).await.unwrap_or_else(|_| file_path.to_owned());

        self.read_state.record(file_path, modified);
    }

    pub async fn guard_write(&self, file_path: impl AsRef<Path>) -> Result<(), GuardWriteError> {
        let file_path = file_path.as_ref();
        let file_path = fs::canonicalize(file_path).await.unwrap_or_else(|_| file_path.to_owned());

        let Some(record) = self.read_state.get(&file_path) else {
            return Err(GuardWriteError::not_read());
        };

        let current = Self::modified_at(&file_path).await?;
        if current > record.timestamp_millis {
            return Err(GuardWriteError::modified_since_read());
        }
        Ok(())
    }

    async fn modified_at(file_path: impl AsRef<Path>) -> Result<u128, GuardWriteError> {
        let file_path = file_path.as_ref();
        let modified = fs::metadata(file_path)
            .await
            .and_then(|metadata| metadata.modified())
            .map_err(|source| GuardWriteError::read_modified(file_path, source))?;

        let since = modified
            .duration_since(UNIX_EPOCH)
            .map_err(|source| GuardWriteError::invalid_modified_time(file_path, source))?;
        Ok(since.as_millis())
    }
}
