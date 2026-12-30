use rig::ProviderError;
use rig::completion::PromptError;
use rig::error::ResponseFault;
use thiserror::Error;

use crate::context::compaction::CompactionError;

#[derive(Debug, Error)]
pub enum AriesError {
    #[error("session {0} is busy")]
    SessionBusy(String),

    #[error("{0}")]
    Streaming(#[source] Box<PromptError>),

    #[error("hook terminated: {0}")]
    HookTerminated(String),

    #[error("{0}")]
    Compaction(#[source] CompactionError),
}

impl AriesError {
    pub fn session_busy(session_id: impl Into<String>) -> Self {
        Self::SessionBusy(session_id.into())
    }

    pub fn streaming(err: PromptError) -> Self {
        Self::Streaming(Box::new(err))
    }

    pub fn hook_terminated(reason: impl Into<String>) -> Self {
        let reason = reason.into();
        Self::HookTerminated(reason)
    }

    pub fn compaction(err: CompactionError) -> Self {
        Self::Compaction(err)
    }

    pub fn is_context_exceeded(&self) -> bool {
        if let AriesError::Streaming(prompt_err) = self
            && let PromptError::Provider(ProviderError::Response(response_err)) =
                prompt_err.as_ref()
        {
            return matches!(response_err.fault, ResponseFault::TooMuch);
        }
        false
    }
}
