use std::io;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum ServeError {
    #[error("failed to initialize database: {0}")]
    Database(#[from] toasty::Error),
    #[error("failed to prepare local IPC endpoint: {0}")]
    Bind(#[from] io::Error),
    #[error("failed to start the job scheduler: {0}")]
    Scheduler(#[from] tokio_cron_scheduler::JobSchedulerError),
    #[error("gRPC server failed: {0}")]
    Transport(#[from] tonic::transport::Error),
}

impl ServeError {
    pub fn database(err: toasty::Error) -> Self {
        Self::Database(err)
    }

    pub fn bind(err: io::Error) -> Self {
        Self::Bind(err)
    }

    pub fn scheduler(err: tokio_cron_scheduler::JobSchedulerError) -> Self {
        Self::Scheduler(err)
    }

    pub fn transport(err: tonic::transport::Error) -> Self {
        Self::Transport(err)
    }
}

#[derive(Debug, Error)]
pub enum ConnectError {
    #[error("IPC socket path is not valid UTF-8")]
    SocketPath,
    #[error("failed to connect to local IPC endpoint: {0}")]
    Endpoint(#[from] tonic::transport::Error),
}

impl ConnectError {
    pub fn socket_path() -> Self {
        Self::SocketPath
    }

    pub fn endpoint(err: tonic::transport::Error) -> Self {
        Self::Endpoint(err)
    }
}
