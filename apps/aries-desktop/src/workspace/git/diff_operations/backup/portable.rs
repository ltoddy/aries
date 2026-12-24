use std::fs::{self, Metadata};
use std::path::Path;

use crate::i18n::tools as text;
use crate::workspace::git::diff_operations::error::{GitOperationError, Result};
use crate::workspace::git::error::GitIoError;

pub fn file_mode(metadata: &Metadata) -> u32 {
    u32::from(metadata.permissions().readonly())
}

pub fn set_mode(path: impl AsRef<Path>, mode: u32) -> Result<()> {
    let path = path.as_ref();
    let mut permissions = fs::metadata(path)
        .map_err(|source| GitIoError::new(text::read_permissions(), path, source))
        .map_err(GitOperationError::from)?
        .permissions();
    permissions.set_readonly(mode != 0);
    fs::set_permissions(path, permissions)
        .map_err(|source| GitIoError::new(text::set_permissions(), path, source))
        .map_err(GitOperationError::from)
}

pub fn sync_directory(_: impl AsRef<Path>) -> Result<()> {
    Ok(())
}
