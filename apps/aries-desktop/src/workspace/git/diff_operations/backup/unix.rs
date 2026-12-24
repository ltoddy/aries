use std::fs::{self, File, Metadata, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::i18n::tools as text;
use crate::workspace::git::diff_operations::error::{GitOperationError, Result};
use crate::workspace::git::error::GitIoError;

pub fn file_mode(metadata: &Metadata) -> u32 {
    metadata.permissions().mode() & 0o7777
}

pub fn set_mode(path: impl AsRef<Path>, mode: u32) -> Result<()> {
    let path = path.as_ref();
    fs::set_permissions(path, Permissions::from_mode(mode))
        .map_err(|source| GitIoError::new(text::set_permissions(), path, source))
        .map_err(GitOperationError::from)
}

pub fn sync_directory(path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    File::open(path)
        .and_then(|file| file.sync_all())
        .map_err(|source| GitIoError::new(text::sync_directory(), path, source))
        .map_err(GitOperationError::from)
}
