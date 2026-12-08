mod definition;
mod error;
mod loader;
#[cfg(test)]
mod tests;

pub use self::definition::{Http, McpDefinition, McpServerConfig, Sse, Stdio};
pub use self::error::McpParseError;
pub use self::loader::McpsLoader;

pub type McpLoadResult<T> = Result<T, McpParseError>;
