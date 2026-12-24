use std::ffi::{OsStr, OsString};
use std::fs::{File, Metadata};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Component, Path};

use rustix::fs::{self as fd_fs, AtFlags, Dir, FileType, Mode, OFlags, RenameFlags, Stat};

use crate::i18n::tools as text;
use crate::workspace::files::file_actions::fs::{reject_git, same_entry, stat_device_and_mode};
use crate::workspace::files::file_actions::{
    FileActionError, FileActionEvent, FileCommand, PreparedAction, validate_basename,
};

pub fn execute(
    action: &PreparedAction,
    name: Option<&str>,
) -> Result<FileActionEvent, FileActionError> {
    let parent_file = open_parent(action)?;
    match &action.command {
        FileCommand::CreateFile { parent, .. } | FileCommand::CreateDirectory { parent, .. } => {
            let name = name.ok_or_else(|| FileActionError::invalid_name(text::enter_name()))?;
            validate_basename(name)?;
            let path = parent.join(name);
            if matches!(action.command, FileCommand::CreateFile { .. }) {
                let file = fd_fs::openat(
                    &parent_file,
                    name,
                    OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY | OFlags::CLOEXEC,
                    Mode::from_raw_mode(0o666),
                )
                .map_err(|error| FileActionError::io(&path, error.into()))?;
                drop(file);
            } else {
                fd_fs::mkdirat(&parent_file, name, Mode::from_raw_mode(0o777))
                    .map_err(|error| FileActionError::io(&path, error.into()))?;
            }
            Ok(FileActionEvent::created(path))
        },
        FileCommand::Rename { path, .. } => {
            let name = name.ok_or_else(|| FileActionError::invalid_name(text::enter_name()))?;
            validate_basename(name)?;
            let to = action.parent.join(name);
            if &to == path {
                return Err(FileActionError::invalid_name(text::name_unchanged()));
            }
            let metadata = action
                .entry_metadata
                .as_ref()
                .ok_or_else(|| FileActionError::refused(text::missing_entry_info()))?;
            rename_without_replacement(&parent_file, path, &to, metadata)?;
            Ok(FileActionEvent::renamed(path.clone(), to))
        },
        FileCommand::Delete { path, .. } => {
            let expected = action
                .entry_metadata
                .as_ref()
                .ok_or_else(|| FileActionError::refused(text::missing_entry_info()))?;
            delete_at(&parent_file, path, expected, &action.root_metadata)?;
            Ok(FileActionEvent::deleted(path.clone()))
        },
    }
}

fn open_parent(action: &PreparedAction) -> Result<File, FileActionError> {
    let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
    let root = fd_fs::open(&action.root, flags, Mode::empty())
        .map(File::from)
        .map_err(|error| FileActionError::io(&action.root, error.into()))?;
    check_file_identity(&root, &action.root, &action.root_metadata)?;
    let relative = action
        .parent
        .strip_prefix(&action.root)
        .map_err(|_| FileActionError::refused(text::parent_outside_root()))?;
    let mut directory = root;
    let mut path = action.root.clone();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(FileActionError::refused(text::invalid_parent()));
        };
        path.push(name);
        directory = open_directory_at(&directory, name, &path)?;
    }
    check_file_identity(&directory, &action.parent, &action.parent_metadata)?;
    Ok(directory)
}

fn check_file_identity(
    file: &File,
    path: impl AsRef<Path>,
    expected: &Metadata,
) -> Result<(), FileActionError> {
    let path = path.as_ref();
    let metadata = file.metadata().map_err(|error| FileActionError::io(path, error))?;
    if !same_entry(&metadata, expected) {
        return Err(changed_entry(path));
    }
    Ok(())
}

fn open_directory_at(
    parent: &File,
    name: &OsStr,
    path: impl AsRef<Path>,
) -> Result<File, FileActionError> {
    let path = path.as_ref();
    fd_fs::openat(
        parent,
        name,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map(File::from)
    .map_err(|error| FileActionError::io(path, error.into()))
}

fn stat_at(parent: &File, name: &OsStr, path: impl AsRef<Path>) -> Result<Stat, FileActionError> {
    let path = path.as_ref();
    fd_fs::statat(parent, name, AtFlags::SYMLINK_NOFOLLOW)
        .map_err(|error| FileActionError::io(path, error.into()))
}

fn stat_matches_metadata(stat: &Stat, expected: &Metadata) -> bool {
    let (device, mode) = stat_device_and_mode(stat);
    device == expected.dev()
        && stat.st_ino == expected.ino()
        && (mode & 0o170000) == (expected.mode() & 0o170000)
}

fn same_stat(left: &Stat, right: &Stat) -> bool {
    left.st_dev == right.st_dev
        && left.st_ino == right.st_ino
        && FileType::from_raw_mode(left.st_mode) == FileType::from_raw_mode(right.st_mode)
}

fn changed_entry(path: impl AsRef<Path>) -> FileActionError {
    let path = path.as_ref();
    FileActionError::refused(text::entry_changed(path.display()))
}

fn rename_without_replacement(
    parent_file: &File,
    from: impl AsRef<Path>,
    to: impl AsRef<Path>,
    expected: &Metadata,
) -> Result<(), FileActionError> {
    let from = from.as_ref();
    let to = to.as_ref();
    let parent = from.parent().ok_or_else(|| FileActionError::refused(text::no_parent()))?;
    if to.parent() != Some(parent) {
        return Err(FileActionError::refused(text::rename_in_place()));
    }
    let from_name =
        from.file_name().ok_or_else(|| FileActionError::refused(text::invalid_old_name()))?;
    let to_name =
        to.file_name().ok_or_else(|| FileActionError::refused(text::invalid_new_name()))?;
    if !stat_matches_metadata(&stat_at(parent_file, from_name, from)?, expected) {
        return Err(changed_entry(from));
    }
    fd_fs::renameat_with(parent_file, from_name, parent_file, to_name, RenameFlags::NOREPLACE)
        .map_err(|error| FileActionError::io(to, error.into()))
}

fn directory_names(file: &File, path: impl AsRef<Path>) -> Result<Vec<OsString>, FileActionError> {
    let path = path.as_ref();
    let directory =
        Dir::read_from(file).map_err(|error| FileActionError::io(path, error.into()))?;
    let mut names = Vec::new();
    for entry in directory {
        let entry = entry.map_err(|error| FileActionError::io(path, error.into()))?;
        let bytes = entry.file_name().to_bytes();
        if matches!(bytes, b"." | b"..") {
            continue;
        }
        if bytes.eq_ignore_ascii_case(b".git") {
            return Err(FileActionError::refused(text::contains_git(path.display())));
        }
        if bytes.is_empty() || bytes.contains(&b'/') {
            return Err(FileActionError::refused(text::invalid_entry_name()));
        }
        names.push(OsStr::from_bytes(bytes).to_owned());
    }
    names.sort_unstable();
    Ok(names)
}

struct DeleteEntry {
    name: OsString,
    stat: Stat,
    directory: Option<DeleteDirectory>,
}

impl DeleteEntry {
    fn new(
        parent: &File,
        name: OsString,
        stat: Stat,
        path: impl AsRef<Path>,
        root: &Metadata,
    ) -> Result<Self, FileActionError> {
        let path = path.as_ref();
        reject_git(path)?;
        if stat_matches_metadata(&stat, root) {
            return Err(FileActionError::refused(text::cannot_delete_root()));
        }
        let directory = if FileType::from_raw_mode(stat.st_mode) == FileType::Directory {
            let file = open_directory_at(parent, &name, path)?;
            let opened =
                fd_fs::fstat(&file).map_err(|error| FileActionError::io(path, error.into()))?;
            if !same_stat(&opened, &stat) {
                return Err(changed_entry(path));
            }
            Some(DeleteDirectory::new(file, path, root)?)
        } else {
            None
        };
        Ok(Self { name, stat, directory })
    }

    fn check(&self, parent: &File, path: impl AsRef<Path>) -> Result<(), FileActionError> {
        let path = path.as_ref();
        if !same_stat(&stat_at(parent, &self.name, path)?, &self.stat) {
            return Err(changed_entry(path));
        }
        if let Some(directory) = &self.directory {
            let opened = fd_fs::fstat(&directory.file)
                .map_err(|error| FileActionError::io(path, error.into()))?;
            if !same_stat(&opened, &self.stat) {
                return Err(changed_entry(path));
            }
        }
        Ok(())
    }

    fn preflight(&self, parent: &File, path: impl AsRef<Path>) -> Result<(), FileActionError> {
        let path = path.as_ref();
        self.check(parent, path)?;
        if let Some(directory) = &self.directory {
            let names = directory_names(&directory.file, path)?;
            if names.len() != directory.entries.len()
                || names.iter().zip(&directory.entries).any(|(name, entry)| name != &entry.name)
            {
                return Err(changed_entry(path));
            }
            for entry in &directory.entries {
                entry.preflight(&directory.file, path.join(&entry.name))?;
            }
        }
        Ok(())
    }

    fn remove(
        &self,
        parent: &File,
        path: impl AsRef<Path>,
        removed: &mut bool,
    ) -> Result<(), FileActionError> {
        let path = path.as_ref();
        self.check(parent, path)?;
        let flags = if let Some(directory) = &self.directory {
            self.preflight(parent, path)?;
            for entry in &directory.entries {
                self.check(parent, path)?;
                entry.remove(&directory.file, path.join(&entry.name), removed)?;
            }
            if !directory_names(&directory.file, path)?.is_empty() {
                return Err(changed_entry(path));
            }
            self.check(parent, path)?;
            AtFlags::REMOVEDIR
        } else {
            AtFlags::empty()
        };
        fd_fs::unlinkat(parent, &self.name, flags)
            .map_err(|error| FileActionError::io(path, error.into()))?;
        *removed = true;
        Ok(())
    }
}

struct DeleteDirectory {
    file: File,
    entries: Vec<DeleteEntry>,
}

impl DeleteDirectory {
    fn new(file: File, path: impl AsRef<Path>, root: &Metadata) -> Result<Self, FileActionError> {
        let path = path.as_ref();
        let names = directory_names(&file, path)?;
        let mut entries = Vec::with_capacity(names.len());
        for name in names {
            let child = path.join(&name);
            let stat = stat_at(&file, &name, &child)?;
            entries.push(DeleteEntry::new(&file, name, stat, &child, root)?);
        }
        Ok(Self { file, entries })
    }
}

fn delete_at(
    parent: &File,
    path: impl AsRef<Path>,
    expected: &Metadata,
    root: &Metadata,
) -> Result<(), FileActionError> {
    let path = path.as_ref();
    let name =
        path.file_name().ok_or_else(|| FileActionError::refused(text::invalid_old_name()))?;
    let stat = stat_at(parent, name, path)?;
    if !stat_matches_metadata(&stat, expected) {
        return Err(changed_entry(path));
    }
    let entry = DeleteEntry::new(parent, name.to_owned(), stat, path, root)?;
    entry.preflight(parent, path)?;
    let mut removed = false;
    entry.remove(parent, path, &mut removed).map_err(|error| {
        if removed { FileActionError::partial_delete(path, io::Error::other(error)) } else { error }
    })
}
