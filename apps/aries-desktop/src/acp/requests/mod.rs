use agent_client_protocol::Error;
use thiserror::Error;
use tokio::time::error::Elapsed;

use crate::i18n::session as text;

#[derive(Debug, Error)]
pub enum RequestError {
    #[error(transparent)]
    Protocol(#[from] Error),
    #[error("{}", text::absolute_cwd())]
    InvalidCwd,
    #[error("{message}")]
    Timeout { message: &'static str, source: Elapsed },
    #[error("{}", text::create_cancelled())]
    CreationCancelled,
    #[error("{}", text::unsupported_version())]
    UnsupportedVersion,
    #[error("{}", text::repeated_cursor())]
    RepeatedCursor,
    #[error("{}", text::stop_timeout())]
    CancellationTimeout,
}

impl RequestError {
    pub fn timeout(message: &'static str, source: Elapsed) -> Self {
        Self::Timeout { message, source }
    }
}

impl From<RequestError> for Error {
    fn from(error: RequestError) -> Self {
        match error {
            RequestError::Protocol(error) => error,
            RequestError::InvalidCwd => Self::invalid_params().data(error.to_string()),
            RequestError::Timeout { .. }
            | RequestError::CreationCancelled
            | RequestError::UnsupportedVersion
            | RequestError::RepeatedCursor
            | RequestError::CancellationTimeout => Self::internal_error().data(error.to_string()),
        }
    }
}

pub mod delete_sessions;
pub mod initialize;
pub mod list_sessions;
pub mod load_session;
pub mod new_session;
pub mod prompt;
pub mod session_management;
pub mod set_session_config_option;
