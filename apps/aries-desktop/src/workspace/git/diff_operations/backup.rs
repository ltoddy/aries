use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use git2::Repository;
use serde::{Deserialize, Serialize};

use crate::i18n::tools as text;
use crate::workspace::git::diff_operations::error::{GitOperationError, Result};
use crate::workspace::git::diff_operations::run_apply;
use crate::workspace::git::diff_operations::validate::{
    repository_root, validate_relative_path, validate_target,
};
use crate::workspace::git::error::{GitIoError, RepositoryError};

static NEXT_BACKUP: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileSnapshot {
    bytes: Option<Vec<u8>>,
    mode: u32,
}

impl FileSnapshot {
    fn new(bytes: Option<Vec<u8>>, mode: u32) -> Self {
        Self { bytes, mode }
    }

    pub fn read(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        match fs::symlink_metadata(path) {
            Ok(metadata) => {
                if !metadata.is_file() || metadata.file_type().is_symlink() {
                    return Err(GitOperationError::non_regular_target());
                }
                Ok(Self::new(
                    Some(
                        fs::read(path).map_err(|source| {
                            GitIoError::new(text::read_snapshot(), path, source)
                        })?,
                    ),
                    file_mode(&metadata),
                ))
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Self::new(None, 0)),
            Err(error) => Err(error)
                .map_err(|source| GitIoError::new(text::snapshot_metadata(), path, source))
                .map_err(GitOperationError::from),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct DiscardBackupEntry {
    #[serde(skip)]
    directory: PathBuf,
    root: PathBuf,
    path: PathBuf,
}

impl DiscardBackupEntry {
    pub fn new(
        directory: impl Into<PathBuf>,
        root: impl Into<PathBuf>,
        path: impl Into<PathBuf>,
    ) -> Self {
        Self { directory: directory.into(), root: root.into(), path: path.into() }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(&self) -> Result<DiscardBackup> {
        let backup = DiscardBackup::load(&self.directory)?;
        if backup.directory() != self.directory
            || backup.root() != self.root
            || backup.path() != self.path
        {
            return Err(GitOperationError::backup_identity_changed());
        }
        Ok(backup)
    }

    fn read_if_present(directory: impl AsRef<Path>) -> Result<Option<Self>> {
        let directory = directory.as_ref();
        let manifest = directory.join("backup.json");
        match manifest.try_exists() {
            Ok(true) => {},
            Ok(false) => return Ok(None),
            Err(error) if error.kind() == ErrorKind::NotADirectory => return Ok(None),
            Err(source) => {
                return Err(GitOperationError::from(GitIoError::new(
                    text::check_manifest(),
                    &manifest,
                    source,
                )));
            },
        }
        let summary: Self = serde_json::from_reader(BufReader::new(backup_manifest(directory)?))
            .map_err(GitOperationError::reading_discard_backup_summary)?;
        if !summary.root.is_absolute() {
            return Err(GitOperationError::relative_backup_root());
        }
        validate_relative_path(&summary.path)?;
        let directory = fs::canonicalize(directory)
            .map_err(|source| GitIoError::new(text::resolve_backup_dir(), directory, source))
            .map_err(GitOperationError::from)?;
        Ok(Some(Self::new(directory, summary.root, summary.path)))
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct DiscardBackup {
    directory: PathBuf,
    root: PathBuf,
    path: PathBuf,
    original: FileSnapshot,
    resulting: FileSnapshot,
}

impl DiscardBackup {
    fn new(
        directory: impl Into<PathBuf>,
        root: impl Into<PathBuf>,
        path: impl Into<PathBuf>,
        original: FileSnapshot,
        resulting: FileSnapshot,
    ) -> Self {
        Self {
            directory: directory.into(),
            root: root.into(),
            path: path.into(),
            original,
            resulting,
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn load(directory: impl AsRef<Path>) -> Result<Self> {
        let directory = directory.as_ref();
        let mut backup: Self = serde_json::from_reader(BufReader::new(backup_manifest(directory)?))
            .map_err(|source| GitOperationError::read_backup(directory, source))?;
        backup.directory = fs::canonicalize(directory)
            .map_err(|source| GitIoError::new(text::resolve_backup_dir(), directory, source))?;
        if !backup.root.is_absolute() {
            return Err(GitOperationError::relative_backup_root());
        }
        validate_relative_path(&backup.path)?;
        Ok(backup)
    }

    pub fn entries(
        base: impl AsRef<Path>,
        directory: impl AsRef<Path>,
    ) -> Result<(Vec<DiscardBackupEntry>, Vec<GitOperationError>)> {
        let base = base.as_ref();
        let directory = directory.as_ref();
        let repository = Repository::discover(directory)
            .map_err(|source| RepositoryError::git(text::discover_backup_repo(), directory, source))
            .map_err(GitOperationError::from)?;
        let root = repository_root(&repository)?;
        let entries = match fs::read_dir(base) {
            Ok(entries) => entries,
            Err(error) if error.kind() == ErrorKind::NotFound => {
                return Ok((Vec::new(), Vec::new()));
            },
            Err(source) => {
                return Err(GitOperationError::from(GitIoError::new(
                    text::list_backups(),
                    base,
                    source,
                )));
            },
        };
        let mut directories = Vec::new();
        let mut errors = Vec::new();
        for entry in entries {
            match entry {
                Ok(entry) => directories.push(entry.path()),
                Err(source) => errors.push(GitOperationError::from(GitIoError::new(
                    text::read_backup_entries(),
                    base,
                    source,
                ))),
            }
        }
        directories.sort_unstable();
        let mut backups = Vec::new();
        for directory in directories {
            match DiscardBackupEntry::read_if_present(&directory) {
                Ok(Some(entry)) if entry.root() == root => backups.push(entry),
                Ok(_) => {},
                Err(error) => errors.push(GitOperationError::backup_entry(directory, error)),
            }
        }
        Ok((backups, errors))
    }

    pub fn restore(&self) -> Result<()> {
        self.restore_inner()
            .map_err(|source| GitOperationError::backup_retained(&self.directory, source))
    }

    fn restore_inner(&self) -> Result<()> {
        let repository =
            Repository::open(&self.root).map_err(GitOperationError::opening_backup_repository)?;
        let root = repository_root(&repository)?;
        if root != self.root {
            return Err(GitOperationError::backup_repository_moved());
        }
        validate_target(&repository, &root, &self.path)?;
        let target = root.join(&self.path);
        if FileSnapshot::read(&target)? != self.resulting {
            return Err(GitOperationError::restore_snapshot_changed());
        }
        match &self.original.bytes {
            Some(bytes) => {
                let parent =
                    target.parent().ok_or_else(GitOperationError::missing_target_parent)?;
                fs::create_dir_all(parent).map_err(|source| {
                    GitIoError::new(text::create_restore_dir(), parent, source)
                })?;
                validate_target(&repository, &root, &self.path)?;
                let temporary = parent.join(format!(".aries-restore-{}", unique_name()?));
                let mut file = private_file(&temporary)?;
                let installation: Result<()> = (|| {
                    file.write_all(bytes).map_err(|source| {
                        GitIoError::new(text::write_restore(), &temporary, source)
                    })?;
                    file.sync_all().map_err(|source| {
                        GitIoError::new(text::sync_restore(), &temporary, source)
                    })?;
                    validate_target(&repository, &root, &self.path)?;
                    if FileSnapshot::read(&target)? != self.resulting {
                        return Err(GitOperationError::restore_install_conflict());
                    }
                    fs::rename(&temporary, &target)
                        .map_err(GitOperationError::installing_restored_content)?;
                    Ok(())
                })();
                if let Err(error) = installation {
                    if let Err(cleanup) = fs::remove_file(&temporary) {
                        return Err(GitOperationError::restore_cleanup(temporary, error, cleanup));
                    }
                    return Err(error);
                }
                set_mode(&target, self.original.mode)
                    .map_err(GitOperationError::restore_permissions)?;
                file.sync_all().map_err(GitOperationError::restore_file_sync)?;
                sync_directory(parent).map_err(GitOperationError::restore_directory_sync)?;
            },
            None => {
                if self.resulting.bytes.is_some() {
                    if FileSnapshot::read(&target)? != self.resulting {
                        return Err(GitOperationError::restore_removal_conflict());
                    }
                    fs::remove_file(&target)
                        .map_err(GitOperationError::restoring_original_file_absence)?;
                    sync_directory(
                        target.parent().ok_or_else(GitOperationError::missing_target_parent)?,
                    )
                    .map_err(GitOperationError::restore_absence_sync)?;
                }
            },
        }
        if FileSnapshot::read(&target).map_err(GitOperationError::restore_final_snapshot)?
            != self.original
        {
            return Err(GitOperationError::restore_result_mismatch());
        }
        Ok(())
    }

    pub fn prepare(
        base: impl AsRef<Path>,
        root: impl Into<PathBuf>,
        path: impl Into<PathBuf>,
        original: FileSnapshot,
        patch: impl AsRef<str>,
    ) -> Result<Self> {
        let base = base.as_ref();
        let patch = patch.as_ref();
        create_private_directory(base)?;
        let directory = base.join(unique_name()?);
        create_private_directory(&directory)?;
        let preview = directory.join("preview");
        create_private_directory(&preview)?;
        let path: PathBuf = path.into();
        let target = preview.join(&path);
        fs::create_dir_all(target.parent().ok_or_else(GitOperationError::missing_preview_parent)?)
            .map_err(|source| GitIoError::new(text::create_preview(), &target, source))?;
        if let Some(bytes) = &original.bytes {
            write_private(&target, bytes)?;
            set_mode(&target, original.mode)?;
        }
        run_apply(&preview, patch, false, true)?;
        run_apply(&preview, patch, false, false)?;
        let mut resulting = FileSnapshot::read(&target)?;
        if original.bytes.is_some() && resulting.bytes.is_some() {
            set_mode(&target, original.mode)?;
            resulting = FileSnapshot::read(&target)?;
        }
        let backup = Self::new(directory, root, path, original, resulting);
        write_private(backup.directory.join("backup.json"), &serde_json::to_vec(&backup)?)?;
        sync_directory(&backup.directory)?;
        sync_directory(base)?;
        Ok(backup)
    }
}

fn backup_manifest(directory: impl AsRef<Path>) -> Result<File> {
    let directory = directory.as_ref();
    let metadata = fs::symlink_metadata(directory)
        .map_err(|source| GitIoError::new(text::read_backup_dir(), directory, source))?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(GitOperationError::invalid_backup_directory());
    }
    let manifest = directory.join("backup.json");
    let metadata = fs::symlink_metadata(&manifest)
        .map_err(|source| GitIoError::new(text::manifest_metadata(), &manifest, source))?;
    if !metadata.is_file() || metadata.file_type().is_symlink() {
        return Err(GitOperationError::non_regular_manifest());
    }
    File::open(&manifest)
        .map_err(|source| GitIoError::new(text::open_manifest(), &manifest, source))
        .map_err(GitOperationError::from)
}

fn unique_name() -> Result<String> {
    let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    Ok(format!(
        "{timestamp:039}-{}-{}",
        std::process::id(),
        NEXT_BACKUP.fetch_add(1, Ordering::Relaxed)
    ))
}

fn create_private_directory(path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    fs::create_dir_all(path)
        .map_err(|source| GitIoError::new(text::create_private_dir(), path, source))?;
    let metadata = fs::symlink_metadata(path)
        .map_err(|source| GitIoError::new(text::private_dir_metadata(), path, source))?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(GitOperationError::non_directory_backup());
    }
    set_mode(path, 0o700)
}

fn write_private(path: impl AsRef<Path>, bytes: &[u8]) -> Result<()> {
    let path = path.as_ref();
    let mut file = private_file(path)?;
    file.write_all(bytes)
        .map_err(|source| GitIoError::new(text::write_snapshot(), path, source))?;
    file.sync_all().map_err(|source| GitIoError::new(text::sync_private_file(), path, source))?;
    Ok(())
}

fn private_file(path: impl AsRef<Path>) -> Result<File> {
    let path = path.as_ref();
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path)
        .map_err(|source| GitIoError::new(text::create_private_file(), path, source))
        .map_err(GitOperationError::from)
}

fn file_mode(metadata: &fs::Metadata) -> u32 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o7777
    }
    #[cfg(not(unix))]
    {
        u32::from(metadata.permissions().readonly())
    }
}

fn set_mode(path: impl AsRef<Path>, mode: u32) -> Result<()> {
    let path = path.as_ref();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|source| GitIoError::new(text::set_permissions(), path, source))?;
    }
    #[cfg(not(unix))]
    {
        let mut permissions = fs::metadata(path)
            .map_err(|source| GitIoError::new(text::read_permissions(), path, source))?
            .permissions();
        permissions.set_readonly(mode != 0);
        fs::set_permissions(path, permissions)
            .map_err(|source| GitIoError::new(text::set_permissions(), path, source))?;
    }
    Ok(())
}

fn sync_directory(path: impl AsRef<Path>) -> Result<()> {
    let path = path.as_ref();
    #[cfg(unix)]
    {
        File::open(path)
            .and_then(|file| file.sync_all())
            .map_err(|source| GitIoError::new(text::sync_directory(), path, source))?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

pub fn verify_discard(
    root: impl AsRef<Path>,
    path: impl AsRef<Path>,
    backup: &DiscardBackup,
) -> Result<()> {
    let root = root.as_ref();
    let path = path.as_ref();
    let target = root.join(path);
    let actual = FileSnapshot::read(&target)?;
    if actual.bytes != backup.resulting.bytes {
        return Err(GitOperationError::discard_result_bytes_mismatch());
    }
    if actual.bytes.is_some() {
        set_mode(&target, backup.resulting.mode).map_err(GitOperationError::discard_permissions)?;
        File::open(&target)
            .and_then(|file| file.sync_all())
            .map_err(|source| GitIoError::new(text::sync_discard(), &target, source))?;
    }
    if FileSnapshot::read(&target)? != backup.resulting {
        return Err(GitOperationError::discard_result_mismatch());
    }
    if let Some(parent) = target.parent() {
        sync_directory(parent)?;
    }
    Ok(())
}
