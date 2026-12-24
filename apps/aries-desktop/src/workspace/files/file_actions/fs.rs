use std::fs::{self, Metadata};
use std::path::{Component, Path, PathBuf};

use crate::i18n::tools as text;
use crate::workspace::files::file_actions::FileActionError;
#[cfg(unix)]
use crate::workspace::files::fs::same_file_identity as same_entry_identity;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", target_os = "linux"))]
mod unix;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod unsupported;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "linux")]
use self::linux::stat_device_and_mode;
#[cfg(target_os = "macos")]
pub use self::macos::basename_error;
#[cfg(target_os = "macos")]
use self::macos::stat_device_and_mode;
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub use self::unix::execute;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub use self::unsupported::execute;
#[cfg(not(any(unix, windows)))]
use self::unsupported::same_entry_identity;
#[cfg(windows)]
pub use self::windows::basename_error;
#[cfg(windows)]
use self::windows::{has_dot_suffix, same_entry_identity};

#[cfg(not(any(target_os = "macos", windows)))]
pub fn basename_error(_: impl AsRef<str>) -> Option<&'static str> {
    None
}

#[cfg(not(windows))]
fn has_dot_suffix(path: impl AsRef<Path>) -> bool {
    let path = path.as_ref();
    let bytes = path.as_os_str().as_encoded_bytes();
    bytes.ends_with(b"/.") || bytes.ends_with(b"/..")
}

pub fn require_absolute(path: impl AsRef<Path>) -> Result<(), FileActionError> {
    let path = path.as_ref();
    if !path.is_absolute()
        || has_dot_suffix(path)
        || path.components().any(|component| matches!(component, Component::ParentDir))
    {
        return Err(FileActionError::refused(text::absolute_path_required()));
    }
    Ok(())
}

pub fn reject_git(path: impl AsRef<Path>) -> Result<(), FileActionError> {
    let path = path.as_ref();
    if path.components().any(|component| {
        matches!(component, Component::Normal(name) if name.to_string_lossy().eq_ignore_ascii_case(".git"))
    }) {
        return Err(FileActionError::refused(text::protected_git()));
    }
    Ok(())
}

pub fn check_containment(
    root: impl AsRef<Path>,
    parent: impl AsRef<Path>,
) -> Result<(), FileActionError> {
    let root = root.as_ref();
    let parent = parent.as_ref();
    if !parent.starts_with(root) {
        return Err(FileActionError::refused(text::parent_outside_root()));
    }
    reject_git(parent)
}

pub fn entry_metadata(path: impl AsRef<Path>) -> Result<Metadata, FileActionError> {
    let path = path.as_ref();
    fs::symlink_metadata(path).map_err(|error| FileActionError::io(path, error))
}

pub fn canonical_directory(path: impl AsRef<Path>) -> Result<PathBuf, FileActionError> {
    let path = path.as_ref();
    let canonical = fs::canonicalize(path).map_err(|error| FileActionError::io(path, error))?;
    if !entry_metadata(&canonical)?.is_dir() {
        return Err(FileActionError::refused(text::not_directory(path.display())));
    }
    Ok(canonical)
}

pub fn check_identity(path: impl AsRef<Path>, expected: &Metadata) -> Result<(), FileActionError> {
    let path = path.as_ref();
    if !same_entry(&entry_metadata(path)?, expected) {
        return Err(FileActionError::refused(text::entry_changed(path.display())));
    }
    Ok(())
}

pub fn same_entry(left: &Metadata, right: &Metadata) -> bool {
    same_entry_identity(left, right) && left.file_type() == right.file_type()
}
