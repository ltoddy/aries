use thiserror::Error;

use crate::terminal::session::*;

#[derive(Debug, Error)]
pub enum StartError {
    #[error(transparent)]
    InvalidDimensions(#[from] InvalidDimensions),
    #[error("{}", text::worker_spawn(source))]
    WorkerSpawn { source: std::io::Error },
}

impl StartError {
    pub fn worker_spawn(source: std::io::Error) -> Self {
        Self::WorkerSpawn { source }
    }
}

#[derive(Debug, Error)]
pub enum WriteError {
    #[error("{}", text::terminal_input_limit(size))]
    TooLarge { size: usize },
    #[error("{}", text::terminal_not_running())]
    NotRunning,
    #[error("{}", text::input_queue_full())]
    QueueFull,
    #[error("{}", text::input_queue_closed())]
    QueueClosed,
    #[error(transparent)]
    Lock(#[from] LockError),
}

impl WriteError {
    pub fn too_large(size: usize) -> Self {
        Self::TooLarge { size }
    }
    pub fn not_running() -> Self {
        Self::NotRunning
    }
    pub fn queue_full() -> Self {
        Self::QueueFull
    }
    pub fn queue_closed() -> Self {
        Self::QueueClosed
    }
}

#[derive(Debug, Error)]
pub enum ResizeError {
    #[error(transparent)]
    InvalidDimensions(#[from] InvalidDimensions),
    #[error("{}", text::resize_queue_closed())]
    QueueClosed,
}

impl ResizeError {
    pub fn queue_closed() -> Self {
        Self::QueueClosed
    }
}

#[derive(Debug, Error)]
pub enum WorkerError {
    #[cfg(not(unix))]
    #[error("{}", text::unix_required())]
    UnsupportedPlatform,
    #[cfg(unix)]
    #[error("{}", text::not_directory(.0.display()))]
    NotDirectory(PathBuf),
    #[cfg(unix)]
    #[error("{}", text::no_pty_fd())]
    MissingFileDescriptor,
    #[cfg(unix)]
    #[error("{}", text::no_shell_pid())]
    MissingProcessId,
    #[cfg(unix)]
    #[error("{}", text::response_overflow())]
    ResponseQueueOverflow,
    #[cfg(unix)]
    #[error("{}", text::pty_write_zero())]
    WriteZero,
    #[error(transparent)]
    Lock(#[from] LockError),
    #[cfg(unix)]
    #[error("{}", text::listener_lock())]
    ListenerLockPoisoned,
    #[cfg(unix)]
    #[error("{}", text::terminal_directory(path.display(), source))]
    ResolveDirectory { path: PathBuf, source: std::io::Error },
    #[cfg(unix)]
    #[error("{}", text::open_pty(source))]
    OpenPty { source: Box<dyn std::error::Error + Send + Sync> },
    #[cfg(unix)]
    #[error("{}", text::clone_pty_reader(source))]
    CloneReader { source: Box<dyn std::error::Error + Send + Sync> },
    #[cfg(unix)]
    #[error("{}", text::take_pty_writer(source))]
    TakeWriter { source: Box<dyn std::error::Error + Send + Sync> },
    #[cfg(unix)]
    #[error("{}", text::pty_nonblocking(source))]
    Nonblocking { source: std::io::Error },
    #[cfg(unix)]
    #[error("{}", text::spawn_shell(shell.display(), directory.display(), source))]
    SpawnShell {
        shell: PathBuf,
        directory: PathBuf,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[cfg(unix)]
    #[error("{}", text::wait_without_pid(source))]
    WaitWithoutProcessId { source: std::io::Error },
    #[cfg(unix)]
    #[error("{}", text::resize_pty(source))]
    ResizePty { source: Box<dyn std::error::Error + Send + Sync> },
    #[cfg(unix)]
    #[error("{}", text::pty_input(source))]
    WriteInput { source: std::io::Error },
    #[cfg(unix)]
    #[error("{}", text::pty_output(source))]
    ReadOutput { source: std::io::Error },
    #[cfg(unix)]
    #[error("{}", text::shell_exit_status(source))]
    CheckExit { source: std::io::Error },
    #[cfg(unix)]
    #[error("{}", text::wait_shell(source))]
    WaitShell { source: std::io::Error },
}

impl WorkerError {
    #[cfg(not(unix))]
    pub fn unsupported_platform() -> Self {
        Self::UnsupportedPlatform
    }
    #[cfg(unix)]
    pub fn missing_file_descriptor() -> Self {
        Self::MissingFileDescriptor
    }
    #[cfg(unix)]
    pub fn missing_process_id() -> Self {
        Self::MissingProcessId
    }
    #[cfg(unix)]
    pub fn response_queue_overflow() -> Self {
        Self::ResponseQueueOverflow
    }
    #[cfg(unix)]
    pub fn write_zero() -> Self {
        Self::WriteZero
    }
    #[cfg(unix)]
    pub fn listener_lock_poisoned() -> Self {
        Self::ListenerLockPoisoned
    }
    #[cfg(unix)]
    pub fn not_directory(path: PathBuf) -> Self {
        Self::NotDirectory(path)
    }
    #[cfg(unix)]
    pub fn resolve_directory(path: PathBuf, source: std::io::Error) -> Self {
        Self::ResolveDirectory { path, source }
    }
    #[cfg(unix)]
    pub fn open_pty(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::OpenPty { source }
    }
    #[cfg(unix)]
    pub fn clone_reader(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::CloneReader { source }
    }
    #[cfg(unix)]
    pub fn take_writer(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::TakeWriter { source }
    }
    #[cfg(unix)]
    pub fn nonblocking(source: std::io::Error) -> Self {
        Self::Nonblocking { source }
    }
    #[cfg(unix)]
    pub fn spawn_shell(
        shell: PathBuf,
        directory: PathBuf,
        source: Box<dyn std::error::Error + Send + Sync>,
    ) -> Self {
        Self::SpawnShell { shell, directory, source }
    }
    #[cfg(unix)]
    pub fn wait_without_process_id(source: std::io::Error) -> Self {
        Self::WaitWithoutProcessId { source }
    }
    #[cfg(unix)]
    pub fn resize_pty(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::ResizePty { source }
    }
    #[cfg(unix)]
    pub fn write_input(source: std::io::Error) -> Self {
        Self::WriteInput { source }
    }
    #[cfg(unix)]
    pub fn read_output(source: std::io::Error) -> Self {
        Self::ReadOutput { source }
    }
    #[cfg(unix)]
    pub fn check_exit(source: std::io::Error) -> Self {
        Self::CheckExit { source }
    }
    #[cfg(unix)]
    pub fn wait_shell(source: std::io::Error) -> Self {
        Self::WaitShell { source }
    }
}
