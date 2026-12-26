use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::path::PathBuf;

use crate::setting::Provider;

#[derive(Debug)]
pub enum SettingError {
    NoModelsConfigured,
    ActiveModelNotFound { provider: Provider, model: String },
    Io { path: PathBuf, source: std::io::Error },
    JsonParse { path: PathBuf, source: serde_json::Error },
    JsonSerialize(serde_json::Error),
}

impl Display for SettingError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoModelsConfigured => f.write_str("no models configured"),
            Self::ActiveModelNotFound { provider, model } => {
                write!(f, "active model `{provider}/{model}` not found in configuration")
            },
            Self::Io { path, source } => write!(f, "io error for {}: {source}", path.display()),
            Self::JsonParse { path, source } => {
                write!(f, "json parse error in {}: {source}", path.display())
            },
            Self::JsonSerialize(source) => write!(f, "json serialize error: {source}"),
        }
    }
}

impl Error for SettingError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::NoModelsConfigured | Self::ActiveModelNotFound { .. } => None,
            Self::Io { source, .. } => Some(source),
            Self::JsonParse { source, .. } | Self::JsonSerialize(source) => Some(source),
        }
    }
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

    pub fn json_serialize(source: serde_json::Error) -> Self {
        Self::JsonSerialize(source)
    }
}
