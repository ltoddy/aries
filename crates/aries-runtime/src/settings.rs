use std::io;
use std::path::{Path, PathBuf};

use rig::completion::Effort;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::sandbox::SandboxMode;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum SettingsError {
    #[error("failed to read settings {}: {source}", path.display())]
    Read { path: PathBuf, source: io::Error },

    #[error("failed to deserialize settings {}: {source}", path.display())]
    Deserialize { path: PathBuf, source: serde_json::Error },

    #[error("failed to serialize settings {}: {source}", path.display())]
    Serialize { path: PathBuf, source: serde_json::Error },

    #[error("failed to write settings {}: {source}", path.display())]
    Write { path: PathBuf, source: io::Error },
}

impl SettingsError {
    fn read(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Read { path: path.into(), source }
    }

    fn deserialize(path: impl Into<PathBuf>, source: serde_json::Error) -> Self {
        Self::Deserialize { path: path.into(), source }
    }

    fn serialize(path: impl Into<PathBuf>, source: serde_json::Error) -> Self {
        Self::Serialize { path: path.into(), source }
    }

    fn write(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Write { path: path.into(), source }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Settings {
    agent: String,
    effort: Effort,
    sandbox_mode: SandboxMode,
}

pub const DEFAULT_AGENT_NAME: &str = "build";

impl Default for Settings {
    fn default() -> Self {
        Self {
            agent: DEFAULT_AGENT_NAME.to_owned(),
            effort: Effort::High,
            sandbox_mode: SandboxMode::default(),
        }
    }
}

impl Settings {
    pub const FILE_NAME: &str = "settings.json";

    pub fn agent(&self) -> &str {
        &self.agent
    }

    pub fn effort(&self) -> Effort {
        self.effort
    }

    pub fn sandbox_mode(&self) -> SandboxMode {
        self.sandbox_mode
    }

    pub fn set_agent(&mut self, agent: impl Into<String>) {
        self.agent = agent.into();
    }

    pub fn set_effort(&mut self, effort: Effort) {
        self.effort = effort;
    }

    pub fn set_sandbox_mode(&mut self, sandbox_mode: SandboxMode) {
        self.sandbox_mode = sandbox_mode;
    }

    pub async fn load(session_dir: impl AsRef<Path>) -> Result<Self, SettingsError> {
        let file_path = session_dir.as_ref().join(Self::FILE_NAME);

        let content = tokio::fs::read_to_string(&file_path)
            .await
            .map_err(|source| SettingsError::read(&file_path, source))?;
        serde_json::from_str(&content)
            .map_err(|source| SettingsError::deserialize(file_path, source))
    }

    pub async fn save(&self, session_dir: impl AsRef<Path>) -> Result<(), SettingsError> {
        let file_path = session_dir.as_ref().join(Self::FILE_NAME);

        let content = serde_json::to_vec_pretty(self)
            .map_err(|source| SettingsError::serialize(&file_path, source))?;
        tokio::fs::write(&file_path, content)
            .await
            .map_err(|source| SettingsError::write(file_path, source))
    }
}
