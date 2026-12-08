use thiserror::Error;

#[derive(Debug, Error)]
pub enum McpParseError {
    #[error("failed to read mcp.json: {0}")]
    Io(#[from] std::io::Error),
    #[error("failed to parse mcp.json: {0}")]
    Json(#[from] serde_json::Error),
}

impl McpParseError {
    pub fn io(err: std::io::Error) -> Self {
        McpParseError::Io(err)
    }

    pub fn json(err: serde_json::Error) -> Self {
        McpParseError::Json(err)
    }
}
