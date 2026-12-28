use std::io;
use std::path::PathBuf;

use aries_settings::SettingError;
use thiserror::Error;

use crate::sandbox::ParseSandboxModeError;
use crate::session::ParseSessionConfigError;
use crate::settings::SettingsError;

#[derive(Debug, Error)]
pub enum SessionError {
    #[error("session {0} is busy")]
    Busy(String),

    #[error("session {0} not found")]
    NotFound(String),

    #[error("{0}")]
    ParseConfig(#[from] ParseSessionConfigError),

    #[error("{0}")]
    ParseSandboxMode(#[from] ParseSandboxModeError),

    #[error("agent not found: {0}")]
    AgentNotFound(String),

    #[error("invalid model and effort value: expected [model key, effort]: {0}")]
    ParseModelEffort(#[source] serde_json::Error),

    #[error("unknown model key: {0}")]
    InvalidModelKey(String),

    #[error("invalid thought level: {0}")]
    InvalidThoughtLevel(String),

    #[error("{0}")]
    Io(#[source] io::Error),

    #[error("{0}")]
    Setting(#[source] SettingError),

    #[error(transparent)]
    Settings(SettingsError),

    #[error("{0}")]
    Db(#[source] toasty::Error),

    #[error("failed to build model http client: {0}")]
    BuildClient(#[source] reqwest::Error),

    #[error("failed to remove session directory {}: {source}", path.display())]
    RemoveSessionDir {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
}

impl SessionError {
    pub fn busy(session_id: impl Into<String>) -> Self {
        Self::Busy(session_id.into())
    }

    pub fn not_found(session_id: impl Into<String>) -> Self {
        Self::NotFound(session_id.into())
    }

    pub fn parse_config(error: ParseSessionConfigError) -> Self {
        Self::ParseConfig(error)
    }

    pub fn parse_sandbox_mode(error: ParseSandboxModeError) -> Self {
        Self::ParseSandboxMode(error)
    }

    pub fn agent_not_found(name: impl Into<String>) -> Self {
        Self::AgentNotFound(name.into())
    }

    pub fn parse_model_effort(error: serde_json::Error) -> Self {
        Self::ParseModelEffort(error)
    }

    pub fn invalid_model_key(key: impl Into<String>) -> Self {
        Self::InvalidModelKey(key.into())
    }

    pub fn invalid_thought_level(level: impl Into<String>) -> Self {
        Self::InvalidThoughtLevel(level.into())
    }

    pub fn io(error: io::Error) -> Self {
        Self::Io(error)
    }

    pub fn setting(error: SettingError) -> Self {
        Self::Setting(error)
    }

    pub fn settings(error: SettingsError) -> Self {
        Self::Settings(error)
    }

    pub fn db(error: toasty::Error) -> Self {
        Self::Db(error)
    }

    pub fn build_client(source: reqwest::Error) -> Self {
        Self::BuildClient(source)
    }

    pub fn remove_session_dir(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::RemoveSessionDir { path: path.into(), source }
    }
}
