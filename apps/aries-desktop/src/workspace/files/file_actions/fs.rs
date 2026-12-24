use std::ffi::OsStr;
use std::fs::{self, File, FileType, Metadata};
use std::io::{self, ErrorKind};
use std::path::{Component, Path, PathBuf};

use crate::i18n::tools as text;
use crate::workspace::files::file_actions::{FileActionError, FileActionEvent, FileCommand};

pub fn require_absolute(path: impl AsRef<Path>) -> Result<(), FileActionError> {
    let path = path.as_ref();
    if !path.is_absolute()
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

pub fn execute(
    command: &FileCommand,
    name: Option<&str>,
) -> Result<FileActionEvent, FileActionError> {
    match command {
        FileCommand::CreateFile { parent, .. } => {
            let path = named_child(parent, name)?;
            File::create_new(&path).map_err(|error| FileActionError::io(&path, error))?;
            Ok(FileActionEvent::created(path))
        },
        FileCommand::CreateDirectory { parent, .. } => {
            let path = named_child(parent, name)?;
            fs::create_dir(&path).map_err(|error| FileActionError::io(&path, error))?;
            Ok(FileActionEvent::created(path))
        },
        FileCommand::Rename { path, .. } => {
            let parent =
                path.parent().ok_or_else(|| FileActionError::refused(text::no_parent()))?;
            let to = named_child(parent, name)?;
            if &to == path {
                return Err(FileActionError::invalid_name(text::name_unchanged()));
            }
            fs::rename(path, &to).map_err(|error| FileActionError::io(&to, error))?;
            Ok(FileActionEvent::renamed(path.clone(), to))
        },
        FileCommand::Delete { path, .. } => {
            let file_type = entry_metadata(path)?.file_type();
            if file_type.is_dir() {
                check_for_git(path)?;
                fs::remove_dir_all(path)
                    .map_err(|error| FileActionError::partial_delete(path, error))?;
            } else {
                remove_leaf(path, file_type).map_err(|error| FileActionError::io(path, error))?;
            }
            Ok(FileActionEvent::deleted(path.clone()))
        },
    }
}

fn remove_leaf(path: impl AsRef<Path>, file_type: FileType) -> io::Result<()> {
    let path = path.as_ref();
    if file_type.is_symlink() {
        match fs::remove_dir_all(path) {
            Err(error) if error.kind() == ErrorKind::NotADirectory => (),
            result => return result,
        }
    }
    fs::remove_file(path)
}

fn named_child(parent: impl AsRef<Path>, name: Option<&str>) -> Result<PathBuf, FileActionError> {
    let parent = parent.as_ref();
    let name = name.ok_or_else(|| FileActionError::invalid_name(text::enter_name()))?;
    if Path::new(name).file_name() != Some(OsStr::new(name)) {
        return Err(FileActionError::invalid_name(text::name_not_path()));
    }
    let path = parent.join(name);
    reject_git(&path)?;
    Ok(path)
}

fn check_for_git(path: impl AsRef<Path>) -> Result<(), FileActionError> {
    let path = path.as_ref();
    let mut pending = vec![path.to_owned()];
    while let Some(directory) = pending.pop() {
        let entries =
            fs::read_dir(&directory).map_err(|error| FileActionError::io(&directory, error))?;
        for entry in entries {
            let entry = entry.map_err(|error| FileActionError::io(&directory, error))?;
            if entry.file_name().eq_ignore_ascii_case(".git") {
                return Err(FileActionError::refused(text::contains_git(path.display())));
            }
            if entry.file_type().map_err(|error| FileActionError::io(entry.path(), error))?.is_dir()
            {
                pending.push(entry.path());
            }
        }
    }
    Ok(())
}
