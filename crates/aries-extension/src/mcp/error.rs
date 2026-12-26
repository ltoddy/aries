use std::error::Error;
use std::{fmt, io};

#[derive(Debug)]
pub enum McpParseError {
    Io(io::Error),
    Json(serde_json::Error),
}

impl fmt::Display for McpParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(source) => write!(f, "failed to read mcp.json: {source}"),
            Self::Json(source) => write!(f, "failed to parse mcp.json: {source}"),
        }
    }
}

impl Error for McpParseError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(source) => Some(source),
            Self::Json(source) => Some(source),
        }
    }
}

impl From<io::Error> for McpParseError {
    fn from(source: io::Error) -> Self {
        Self::io(source)
    }
}

impl From<serde_json::Error> for McpParseError {
    fn from(source: serde_json::Error) -> Self {
        Self::json(source)
    }
}

impl McpParseError {
    pub fn io(err: std::io::Error) -> Self {
        McpParseError::Io(err)
    }

    pub fn json(err: serde_json::Error) -> Self {
        McpParseError::Json(err)
    }
}
