use std::fmt::{Display, Formatter};
use std::str::FromStr;

use thiserror::Error;

#[derive(Clone, Copy, Debug)]
pub enum SessionConfig {
    // Model,
    // ThoughtLevel,
    Mode,
    ModelEffort,
    SandboxMode,
}

#[derive(Clone, Debug, Eq, Error, PartialEq)]
#[error("invalid session config ID `{0}`: expected `mode`, `model and effort`, or `sandbox mode`")]
pub struct ParseSessionConfigError(String);

impl ParseSessionConfigError {
    pub fn new(config_id: impl Into<String>) -> Self {
        Self(config_id.into())
    }
}

impl Display for SessionConfig {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            // SessionConfig::Model => write!(f, "model"),
            // SessionConfig::ThoughtLevel => write!(f, "thought level"),
            SessionConfig::Mode => write!(f, "mode"),
            SessionConfig::ModelEffort => write!(f, "model and effort"),
            SessionConfig::SandboxMode => write!(f, "sandbox mode"),
        }
    }
}

impl FromStr for SessionConfig {
    type Err = ParseSessionConfigError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim() {
            // "model" => Ok(Self::Model),
            // "thought level" => Ok(Self::ThoughtLevel),
            "mode" => Ok(Self::Mode),
            "model and effort" => Ok(Self::ModelEffort),
            "sandbox mode" => Ok(Self::SandboxMode),
            _ => Err(ParseSessionConfigError::new(s)),
        }
    }
}
