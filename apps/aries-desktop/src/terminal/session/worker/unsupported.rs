use std::path::PathBuf;

use thiserror::Error;

use crate::i18n::tools as text;
use crate::terminal::session::GridSize;
use crate::terminal::session::worker::Worker;

pub const AVAILABLE: bool = false;

#[derive(Debug, Error)]
#[error("{}", text::terminal_unsupported())]
pub struct UnsupportedPlatform;

impl UnsupportedPlatform {
    fn new() -> Self {
        Self
    }
}

pub fn run(_: PathBuf, _: GridSize, _: Worker) -> Result<(), UnsupportedPlatform> {
    Err(UnsupportedPlatform::new())
}
