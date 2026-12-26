use std::error::Error;
use std::{fmt, io};

#[derive(Debug)]
pub enum ServeError {
    Database(toasty::Error),
    Bind(io::Error),
    Scheduler(tokio_cron_scheduler::JobSchedulerError),
    Transport(tonic::transport::Error),
}

impl fmt::Display for ServeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Database(source) => write!(f, "failed to initialize database: {source}"),
            Self::Bind(source) => write!(f, "failed to prepare local IPC endpoint: {source}"),
            Self::Scheduler(source) => write!(f, "failed to start the job scheduler: {source}"),
            Self::Transport(source) => write!(f, "gRPC server failed: {source}"),
        }
    }
}

impl Error for ServeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Database(source) => Some(source),
            Self::Bind(source) => Some(source),
            Self::Scheduler(source) => Some(source),
            Self::Transport(source) => Some(source),
        }
    }
}

impl From<toasty::Error> for ServeError {
    fn from(source: toasty::Error) -> Self {
        Self::database(source)
    }
}

impl From<io::Error> for ServeError {
    fn from(source: io::Error) -> Self {
        Self::bind(source)
    }
}

impl From<tokio_cron_scheduler::JobSchedulerError> for ServeError {
    fn from(source: tokio_cron_scheduler::JobSchedulerError) -> Self {
        Self::scheduler(source)
    }
}

impl From<tonic::transport::Error> for ServeError {
    fn from(source: tonic::transport::Error) -> Self {
        Self::transport(source)
    }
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

#[derive(Debug)]
pub enum ConnectError {
    SocketPath,
    Endpoint(tonic::transport::Error),
}

impl fmt::Display for ConnectError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SocketPath => f.write_str("IPC socket path is not valid UTF-8"),
            Self::Endpoint(source) => {
                write!(f, "failed to connect to local IPC endpoint: {source}")
            },
        }
    }
}

impl Error for ConnectError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::SocketPath => None,
            Self::Endpoint(source) => Some(source),
        }
    }
}

impl From<tonic::transport::Error> for ConnectError {
    fn from(source: tonic::transport::Error) -> Self {
        Self::endpoint(source)
    }
}

impl ConnectError {
    pub fn socket_path() -> Self {
        Self::SocketPath
    }

    pub fn endpoint(err: tonic::transport::Error) -> Self {
        Self::Endpoint(err)
    }
}
