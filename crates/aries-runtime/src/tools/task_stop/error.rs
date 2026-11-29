use thiserror::Error;

use crate::tools::task::StopTaskError;

#[derive(Debug, Error)]
pub enum TaskStopError {
    #[error(transparent)]
    Stop(#[from] StopTaskError),
}

impl TaskStopError {
    pub fn stop(err: StopTaskError) -> Self {
        Self::Stop(err)
    }
}
