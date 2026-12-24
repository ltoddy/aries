use thiserror::Error;

use crate::i18n::tools as text;
use crate::terminal::session::{InvalidDimensions, LockError};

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
