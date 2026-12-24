use std::sync::{Mutex, MutexGuard};

use alacritty_terminal::grid::Dimensions as GridDimensions;
use thiserror::Error;

use crate::i18n::tools as text;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Status {
    Starting,
    #[cfg_attr(not(unix), expect(dead_code, reason = "only constructed by the Unix worker"))]
    Running,
    #[cfg_attr(not(unix), expect(dead_code, reason = "only constructed by the Unix worker"))]
    Exited {
        code: u32,
        signal: Option<String>,
    },
    Failed(String),
}

impl Status {
    pub fn starting() -> Self {
        Self::Starting
    }
    #[cfg(unix)]
    pub fn running() -> Self {
        Self::Running
    }
    #[cfg(unix)]
    pub fn exited(code: u32, signal: Option<String>) -> Self {
        Self::Exited { code, signal }
    }
    pub fn failed(error: impl std::fmt::Display) -> Self {
        Self::Failed(error.to_string())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Dimensions {
    pub columns: usize,
    pub lines: usize,
}

impl Dimensions {
    pub fn new(columns: usize, lines: usize) -> Self {
        Self { columns, lines }
    }
}

impl GridDimensions for Dimensions {
    fn total_lines(&self) -> usize {
        self.lines
    }
    fn screen_lines(&self) -> usize {
        self.lines
    }
    fn columns(&self) -> usize {
        self.columns
    }
}

#[derive(Debug, Error)]
#[error("{}", text::invalid_dimensions(.dimensions.columns, .dimensions.lines))]
pub struct InvalidDimensions {
    pub dimensions: Dimensions,
}

impl InvalidDimensions {
    pub fn new(dimensions: Dimensions) -> Self {
        Self { dimensions }
    }
}

#[derive(Debug, Error)]
#[error("{}", message())]
pub struct LockError {
    message: fn() -> &'static str,
}

impl LockError {
    pub fn new(message: fn() -> &'static str) -> Self {
        Self { message }
    }
}

fn lock<'a, T>(
    mutex: &'a Mutex<T>,
    message: fn() -> &'static str,
) -> Result<MutexGuard<'a, T>, LockError> {
    mutex.lock().map_err(|_| LockError::new(message))
}

mod error;
mod runtime;
mod screen;
mod worker;

pub use self::error::{StartError, WriteError};
pub use self::runtime::Session;
pub use self::screen::GridSize;
use self::screen::Screen;
pub use self::worker::AVAILABLE;

fn validate_dimensions(dimensions: Dimensions) -> Result<(), InvalidDimensions> {
    if !(2..=1000).contains(&dimensions.columns) || !(1..=1000).contains(&dimensions.lines) {
        return Err(InvalidDimensions::new(dimensions));
    }
    Ok(())
}
