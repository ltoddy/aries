use std::path::PathBuf;

use thiserror::Error;

use crate::setting::Provider;

#[derive(Debug, Error)]
pub enum SettingError {
    #[error("no models configured")]
    NoModelsConfigured,

    #[error("active model `{provider}/{model}` not found in configuration")]
    ActiveModelNotFound { provider: Provider, model: String },

    #[error("io error for {}: {source}", path.display())]
    Io { path: PathBuf, source: std::io::Error },

    #[error("json parse error in {}: {source}", path.display())]
    JsonParse { path: PathBuf, source: serde_json::Error },

    #[error("json serialize error: {0}")]
    JsonSerialize(#[from] serde_json::Error),
}

impl SettingError {
    pub fn no_models_configured() -> Self {
        Self::NoModelsConfigured
    }

    pub fn not_found(provider: &Provider, model: &str) -> Self {
        Self::ActiveModelNotFound { provider: provider.clone(), model: model.to_owned() }
    }

    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io { path: path.into(), source }
    }

    pub fn json_parse(path: impl Into<PathBuf>, source: serde_json::Error) -> Self {
        Self::JsonParse { path: path.into(), source }
    }
}
