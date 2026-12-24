#[cfg(not(any(unix, windows)))]
use std::fs::Metadata;

use crate::i18n::tools as text;
use crate::workspace::files::file_actions::{FileActionError, FileActionEvent, PreparedAction};

pub fn execute(_: &PreparedAction, _: Option<&str>) -> Result<FileActionEvent, FileActionError> {
    Err(FileActionError::unsupported(text::unsafe_platform()))
}

#[cfg(not(any(unix, windows)))]
pub fn same_entry_identity(_: &Metadata, _: &Metadata) -> bool {
    false
}
