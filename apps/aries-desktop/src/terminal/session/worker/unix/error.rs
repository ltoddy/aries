use std::path::PathBuf;

use thiserror::Error;

use crate::i18n::tools as text;
use crate::terminal::session::LockError;

#[derive(Debug, Error)]
pub enum WorkerError {
    #[error("{}", text::not_directory(.0.display()))]
    NotDirectory(PathBuf),
    #[error("{}", text::no_pty_fd())]
    MissingFileDescriptor,
    #[error("{}", text::no_shell_pid())]
    MissingProcessId,
    #[error("{}", text::response_overflow())]
    ResponseQueueOverflow,
    #[error("{}", text::pty_write_zero())]
    WriteZero,
    #[error(transparent)]
    Lock(#[from] LockError),
    #[error("{}", text::listener_lock())]
    ListenerLockPoisoned,
    #[error("{}", text::terminal_directory(path.display(), source))]
    ResolveDirectory { path: PathBuf, source: std::io::Error },
    #[error("{}", text::open_pty(source))]
    OpenPty { source: Box<dyn std::error::Error + Send + Sync> },
    #[error("{}", text::clone_pty_reader(source))]
    CloneReader { source: Box<dyn std::error::Error + Send + Sync> },
    #[error("{}", text::take_pty_writer(source))]
    TakeWriter { source: Box<dyn std::error::Error + Send + Sync> },
    #[error("{}", text::pty_nonblocking(source))]
    Nonblocking { source: std::io::Error },
    #[error("{}", text::spawn_shell(shell.display(), directory.display(), source))]
    SpawnShell {
        shell: PathBuf,
        directory: PathBuf,
        source: Box<dyn std::error::Error + Send + Sync>,
    },
    #[error("{}", text::wait_without_pid(source))]
    WaitWithoutProcessId { source: std::io::Error },
    #[error("{}", text::resize_pty(source))]
    ResizePty { source: Box<dyn std::error::Error + Send + Sync> },
    #[error("{}", text::pty_input(source))]
    WriteInput { source: std::io::Error },
    #[error("{}", text::pty_output(source))]
    ReadOutput { source: std::io::Error },
    #[error("{}", text::shell_exit_status(source))]
    CheckExit { source: std::io::Error },
    #[error("{}", text::wait_shell(source))]
    WaitShell { source: std::io::Error },
}

impl WorkerError {
    pub fn missing_file_descriptor() -> Self {
        Self::MissingFileDescriptor
    }
    pub fn missing_process_id() -> Self {
        Self::MissingProcessId
    }
    pub fn response_queue_overflow() -> Self {
        Self::ResponseQueueOverflow
    }
    pub fn write_zero() -> Self {
        Self::WriteZero
    }
    pub fn listener_lock_poisoned() -> Self {
        Self::ListenerLockPoisoned
    }
    pub fn not_directory(path: impl Into<PathBuf>) -> Self {
        Self::NotDirectory(path.into())
    }
    pub fn resolve_directory(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::ResolveDirectory { path: path.into(), source }
    }
    pub fn open_pty(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::OpenPty { source }
    }
    pub fn clone_reader(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::CloneReader { source }
    }
    pub fn take_writer(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::TakeWriter { source }
    }
    pub fn nonblocking(source: std::io::Error) -> Self {
        Self::Nonblocking { source }
    }
    pub fn spawn_shell(
        shell: impl Into<PathBuf>,
        directory: impl Into<PathBuf>,
        source: Box<dyn std::error::Error + Send + Sync>,
    ) -> Self {
        Self::SpawnShell { shell: shell.into(), directory: directory.into(), source }
    }
    pub fn wait_without_process_id(source: std::io::Error) -> Self {
        Self::WaitWithoutProcessId { source }
    }
    pub fn resize_pty(source: Box<dyn std::error::Error + Send + Sync>) -> Self {
        Self::ResizePty { source }
    }
    pub fn write_input(source: std::io::Error) -> Self {
        Self::WriteInput { source }
    }
    pub fn read_output(source: std::io::Error) -> Self {
        Self::ReadOutput { source }
    }
    pub fn check_exit(source: std::io::Error) -> Self {
        Self::CheckExit { source }
    }
    pub fn wait_shell(source: std::io::Error) -> Self {
        Self::WaitShell { source }
    }
}
