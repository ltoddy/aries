use thiserror::Error;

#[derive(Debug, Error)]
pub enum BatchError {
    #[error("nested batch calls are not allowed")]
    NestedBatch,

    #[error("batch supports at most {max} calls, got {actual}")]
    TooManyCalls { max: usize, actual: usize },

    #[error("tool '{0}' not found or not supported in batch")]
    UnsupportedTool(String),

    #[error("invalid parameters for tool '{tool}': {source}")]
    InvalidParameters { tool: String, source: serde_json::Error },

    #[error("failed to serialize output for tool '{tool}': {source}")]
    SerializeOutput { tool: String, source: serde_json::Error },

    #[error("tool '{tool}' failed: {source}")]
    ToolExecution { tool: String, source: Box<dyn std::error::Error + Send + Sync + 'static> },
}

impl BatchError {
    pub fn nested_batch() -> Self {
        Self::NestedBatch
    }

    pub fn too_many_calls(max: usize, actual: usize) -> Self {
        Self::TooManyCalls { max, actual }
    }

    pub fn unsupported_tool(tool: impl Into<String>) -> Self {
        Self::UnsupportedTool(tool.into())
    }

    pub fn invalid_parameters(tool: impl Into<String>, source: serde_json::Error) -> Self {
        let tool = tool.into();

        Self::InvalidParameters { tool, source }
    }

    pub fn serialize_output(tool: impl Into<String>, source: serde_json::Error) -> Self {
        let tool = tool.into();

        Self::SerializeOutput { tool, source }
    }

    pub fn tool_execution(
        tool: impl Into<String>,
        source: impl std::error::Error + Send + Sync + 'static,
    ) -> Self {
        let tool = tool.into();

        Self::ToolExecution { tool, source: Box::new(source) }
    }
}
