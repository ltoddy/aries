use std::path::PathBuf;

use thiserror::Error;

use crate::i18n::tools as text;
use crate::workspace::git::diff_patch::PatchError;
use crate::workspace::git::error::{GitIoError, RepositoryError};
use crate::workspace::git::index::UpdateIndexError;

pub type Result<T> = std::result::Result<T, GitOperationError>;

#[derive(Debug, Error)]
pub enum GitOperationError {
    #[error("{}", text::nonregular_target())]
    NonRegularTarget,
    #[error("{}", text::backup_changed())]
    BackupIdentityChanged,
    #[error("{}", text::backup_root_relative())]
    RelativeBackupRoot,
    #[error("{}", text::backup_repo_moved())]
    BackupRepositoryMoved,
    #[error("{}", text::restore_changed())]
    RestoreSnapshotChanged,
    #[error("{}", text::restore_install_conflict())]
    RestoreInstallConflict,
    #[error("{}", text::restore_removal_conflict())]
    RestoreRemovalConflict,
    #[error("{}", text::restore_mismatch())]
    RestoreResultMismatch,
    #[error("{}", text::ambiguous_changes())]
    AmbiguousFileChanges,
    #[error("{}", text::wrong_change_group())]
    InvalidActionGroup,
    #[error("{}", text::stale_diff())]
    StaleDiff,
    #[error("{}", text::invalid_index_action())]
    InvalidFileIndexAction,
    #[error("{}", text::changed_before_index())]
    DiffChangedBeforeIndexOperation,
    #[error("{}", text::changed_before_apply())]
    DiffChangedBeforeApply,
    #[error("{}", text::worktree_changed())]
    WorktreeChangedBeforeApply,
    #[error("{}", text::discard_bytes_mismatch())]
    DiscardResultBytesMismatch,
    #[error("{}", text::discard_mismatch())]
    DiscardResultMismatch,
    #[error("{}", text::single_file_patch())]
    ExpectedOneFilePatch,
    #[error("{}", text::binary_write())]
    BinaryWriteUnsupported,
    #[error("{}", text::unsupported_delta())]
    UnsupportedDelta,
    #[error("{}", text::unsupported_file_mode())]
    UnsupportedFileMode,
    #[error("{}", text::unsupported_metadata())]
    UnsupportedMetadata,
    #[error("{}", text::relative_path_required())]
    InvalidRelativePath,
    #[error("{}", text::traversal())]
    PathTraversal,
    #[error("{}", text::metadata_path())]
    MetadataPath,
    #[error("{}", text::metadata_target())]
    MetadataTarget,
    #[error("{}", text::symlink_target())]
    SymlinkTarget,
    #[error("{}", text::nondirectory_ancestor())]
    NonDirectoryAncestor,
    #[error("{}", text::nested_repo())]
    NestedRepository,
    #[error("{}", text::special_file())]
    SpecialFileTarget,
    #[error("{}", text::unsupported_file_mode())]
    UnsupportedIndexMode,
    #[error("{}", text::conflict_first())]
    ConflictedFile,
    #[error("{}", text::unsupported_status())]
    UnsupportedStatus,
    #[error("{}", text::partial_rename())]
    PartialRenameUnsupported,
    #[error("{}", text::invalid_backup_dir())]
    InvalidBackupDirectory,
    #[error("{}", text::nonregular_manifest())]
    NonRegularManifest,
    #[error("{}", text::nondirectory_backup())]
    NonDirectoryBackup,
    #[error("{}", text::git_write_lock())]
    WriteLockPoisoned,
    #[error("{}", text::missing_target_parent())]
    MissingTargetParent,
    #[error("{}", text::missing_preview_parent())]
    MissingPreviewParent,
    #[error("{}", text::patch_unavailable())]
    PatchUnavailable,
    #[error("{}", text::missing_delta())]
    MissingFileDelta,
    #[error("{}", text::no_workdir())]
    NoWorkdir,
    #[error("{}", text::apply_stdin())]
    ApplyStdinUnavailable,
    #[error("{}", text::read_backup_summary())]
    ReadingDiscardBackupSummary { source: serde_json::Error },
    #[error("{}", text::open_backup_repo())]
    OpeningBackupRepository { source: git2::Error },
    #[error("{}", text::install_restored())]
    InstallingRestoredContent { source: std::io::Error },
    #[error("{}", text::restore_permissions())]
    RestorePermissions { source: Box<GitOperationError> },
    #[error("{}", text::restore_file_sync())]
    RestoreFileSync { source: std::io::Error },
    #[error("{}", text::restore_dir_sync())]
    RestoreDirectorySync { source: Box<GitOperationError> },
    #[error("{}", text::restore_absence())]
    RestoringOriginalFileAbsence { source: std::io::Error },
    #[error("{}", text::restore_absence_sync())]
    RestoreAbsenceSync { source: Box<GitOperationError> },
    #[error("{}", text::restore_final_snapshot())]
    RestoreFinalSnapshot { source: Box<GitOperationError> },
    #[error("{}", text::non_utf8_patch())]
    NonUtf8WritePatch { source: std::string::FromUtf8Error },
    #[error("{}", text::index_update_failed())]
    UpdatingGitIndex { source: UpdateIndexError },
    #[error("{}", text::backup_failed())]
    PrepareBackup { source: Box<GitOperationError> },
    #[error("{}", text::discard_permissions())]
    DiscardPermissions { source: Box<GitOperationError> },
    #[error("{}", text::resolve_workdir())]
    ResolvingRepositoryWorkdir { source: std::io::Error },
    #[error("{}", text::index_path_utf8())]
    IndexPathIsNotUtf8 { source: std::str::Utf8Error },
    #[error("{}", text::start_apply())]
    StartingGitApply { source: std::io::Error },
    #[error("{}", text::repo_failed())]
    Repository { source: RepositoryError },
    #[error("{}", text::git_io_failed())]
    Io { source: GitIoError },
    #[error("{}", text::serialize_backup())]
    Serialize { source: serde_json::Error },
    #[error("{}", text::backup_timestamp())]
    Clock { source: std::time::SystemTimeError },
    #[error("{}", text::patch_failed())]
    Patch { source: PatchError },
    #[error("{}", text::backup_retained(directory.display()))]
    BackupRetained { directory: PathBuf, source: Box<GitOperationError> },
    #[error("{}", text::restore_cleanup(temporary.display(), cleanup))]
    RestoreCleanup { temporary: PathBuf, cleanup: std::io::Error, source: Box<GitOperationError> },
    #[error("{}", text::discard_verification(directory.display()))]
    DiscardVerification { directory: PathBuf, source: Box<GitOperationError> },
    #[error("{}", text::index_patch_failed())]
    ApplyingPartialIndexPatch { source: Box<GitOperationError> },
    #[error("{}", text::bad_backup_entry(directory.display()))]
    BackupEntry { directory: PathBuf, source: Box<GitOperationError> },
    #[error("{}", text::bad_backup(directory.display()))]
    ReadBackup { directory: PathBuf, source: serde_json::Error },
    #[error("{}", text::skipped_backups(count, details))]
    BackupEntries { count: usize, details: String },
    #[error("{}", text::wait_apply(apply_phase(*check)))]
    WaitApply { check: bool, source: std::io::Error },
    #[error("{}", text::send_apply(apply_phase(*check)))]
    SendPatch { check: bool, source: Box<GitOperationError> },
    #[error("{}", text::apply_failed(status, apply_phase(*check), stderr))]
    ApplyFailed { check: bool, status: std::process::ExitStatus, stderr: String },
    #[error("{}: {stderr}", offset_diagnostic(*check))]
    ApplyOffset { check: bool, stderr: String },
    #[error("{}", text::wrong_backup_repo())]
    BackupRepositoryMismatch,
}

impl GitOperationError {
    pub fn backup_entries(count: usize, details: String) -> Self {
        Self::BackupEntries { count, details }
    }

    pub fn non_regular_target() -> Self {
        Self::NonRegularTarget
    }
    pub fn backup_identity_changed() -> Self {
        Self::BackupIdentityChanged
    }
    pub fn relative_backup_root() -> Self {
        Self::RelativeBackupRoot
    }
    pub fn backup_repository_moved() -> Self {
        Self::BackupRepositoryMoved
    }
    pub fn restore_snapshot_changed() -> Self {
        Self::RestoreSnapshotChanged
    }
    pub fn restore_install_conflict() -> Self {
        Self::RestoreInstallConflict
    }
    pub fn restore_removal_conflict() -> Self {
        Self::RestoreRemovalConflict
    }
    pub fn restore_result_mismatch() -> Self {
        Self::RestoreResultMismatch
    }
    pub fn ambiguous_file_changes() -> Self {
        Self::AmbiguousFileChanges
    }
    pub fn invalid_action_group() -> Self {
        Self::InvalidActionGroup
    }
    pub fn stale_diff() -> Self {
        Self::StaleDiff
    }
    pub fn invalid_file_index_action() -> Self {
        Self::InvalidFileIndexAction
    }
    pub fn diff_changed_before_index_operation() -> Self {
        Self::DiffChangedBeforeIndexOperation
    }
    pub fn diff_changed_before_apply() -> Self {
        Self::DiffChangedBeforeApply
    }
    pub fn worktree_changed_before_apply() -> Self {
        Self::WorktreeChangedBeforeApply
    }
    pub fn discard_result_bytes_mismatch() -> Self {
        Self::DiscardResultBytesMismatch
    }
    pub fn discard_result_mismatch() -> Self {
        Self::DiscardResultMismatch
    }
    pub fn expected_one_file_patch() -> Self {
        Self::ExpectedOneFilePatch
    }
    pub fn binary_write_unsupported() -> Self {
        Self::BinaryWriteUnsupported
    }
    pub fn unsupported_delta() -> Self {
        Self::UnsupportedDelta
    }
    pub fn unsupported_file_mode() -> Self {
        Self::UnsupportedFileMode
    }
    pub fn unsupported_metadata() -> Self {
        Self::UnsupportedMetadata
    }
    pub fn invalid_relative_path() -> Self {
        Self::InvalidRelativePath
    }
    pub fn path_traversal() -> Self {
        Self::PathTraversal
    }
    pub fn metadata_path() -> Self {
        Self::MetadataPath
    }
    pub fn metadata_target() -> Self {
        Self::MetadataTarget
    }
    pub fn symlink_target() -> Self {
        Self::SymlinkTarget
    }
    pub fn non_directory_ancestor() -> Self {
        Self::NonDirectoryAncestor
    }
    pub fn nested_repository() -> Self {
        Self::NestedRepository
    }
    pub fn special_file_target() -> Self {
        Self::SpecialFileTarget
    }
    pub fn unsupported_index_mode() -> Self {
        Self::UnsupportedIndexMode
    }
    pub fn conflicted_file() -> Self {
        Self::ConflictedFile
    }
    pub fn unsupported_status() -> Self {
        Self::UnsupportedStatus
    }
    pub fn partial_rename_unsupported() -> Self {
        Self::PartialRenameUnsupported
    }
    pub fn invalid_backup_directory() -> Self {
        Self::InvalidBackupDirectory
    }
    pub fn non_regular_manifest() -> Self {
        Self::NonRegularManifest
    }
    pub fn non_directory_backup() -> Self {
        Self::NonDirectoryBackup
    }
    pub fn write_lock_poisoned() -> Self {
        Self::WriteLockPoisoned
    }
    pub fn missing_target_parent() -> Self {
        Self::MissingTargetParent
    }
    pub fn missing_preview_parent() -> Self {
        Self::MissingPreviewParent
    }
    pub fn patch_unavailable() -> Self {
        Self::PatchUnavailable
    }
    pub fn missing_file_delta() -> Self {
        Self::MissingFileDelta
    }
    pub fn no_workdir() -> Self {
        Self::NoWorkdir
    }
    pub fn apply_stdin_unavailable() -> Self {
        Self::ApplyStdinUnavailable
    }
    pub fn reading_discard_backup_summary(source: serde_json::Error) -> Self {
        Self::ReadingDiscardBackupSummary { source }
    }
    pub fn opening_backup_repository(source: git2::Error) -> Self {
        Self::OpeningBackupRepository { source }
    }
    pub fn installing_restored_content(source: std::io::Error) -> Self {
        Self::InstallingRestoredContent { source }
    }
    pub fn restore_permissions(source: GitOperationError) -> Self {
        Self::RestorePermissions { source: Box::new(source) }
    }
    pub fn restore_file_sync(source: std::io::Error) -> Self {
        Self::RestoreFileSync { source }
    }
    pub fn restore_directory_sync(source: GitOperationError) -> Self {
        Self::RestoreDirectorySync { source: Box::new(source) }
    }
    pub fn restoring_original_file_absence(source: std::io::Error) -> Self {
        Self::RestoringOriginalFileAbsence { source }
    }
    pub fn restore_absence_sync(source: GitOperationError) -> Self {
        Self::RestoreAbsenceSync { source: Box::new(source) }
    }
    pub fn restore_final_snapshot(source: GitOperationError) -> Self {
        Self::RestoreFinalSnapshot { source: Box::new(source) }
    }
    pub fn non_utf8_write_patch(source: std::string::FromUtf8Error) -> Self {
        Self::NonUtf8WritePatch { source }
    }
    pub fn updating_git_index(source: UpdateIndexError) -> Self {
        Self::UpdatingGitIndex { source }
    }
    pub fn prepare_backup(source: GitOperationError) -> Self {
        Self::PrepareBackup { source: Box::new(source) }
    }
    pub fn discard_permissions(source: GitOperationError) -> Self {
        Self::DiscardPermissions { source: Box::new(source) }
    }
    pub fn resolving_repository_workdir(source: std::io::Error) -> Self {
        Self::ResolvingRepositoryWorkdir { source }
    }
    pub fn index_path_is_not_utf8(source: std::str::Utf8Error) -> Self {
        Self::IndexPathIsNotUtf8 { source }
    }
    pub fn starting_git_apply(source: std::io::Error) -> Self {
        Self::StartingGitApply { source }
    }
    pub fn backup_retained(directory: impl Into<PathBuf>, source: GitOperationError) -> Self {
        Self::BackupRetained { directory: directory.into(), source: Box::new(source) }
    }
    pub fn discard_verification(directory: impl Into<PathBuf>, source: GitOperationError) -> Self {
        Self::DiscardVerification { directory: directory.into(), source: Box::new(source) }
    }
    pub fn backup_entry(directory: impl Into<PathBuf>, source: GitOperationError) -> Self {
        Self::BackupEntry { directory: directory.into(), source: Box::new(source) }
    }
    pub fn restore_cleanup(
        temporary: impl Into<PathBuf>,
        source: GitOperationError,
        cleanup: std::io::Error,
    ) -> Self {
        Self::RestoreCleanup { temporary: temporary.into(), source: Box::new(source), cleanup }
    }
    pub fn applying_partial_index_patch(source: GitOperationError) -> Self {
        Self::ApplyingPartialIndexPatch { source: Box::new(source) }
    }
    pub fn read_backup(directory: impl Into<PathBuf>, source: serde_json::Error) -> Self {
        Self::ReadBackup { directory: directory.into(), source }
    }
    pub fn wait_apply(check: bool, source: std::io::Error) -> Self {
        Self::WaitApply { check, source }
    }
    pub fn send_patch(check: bool, source: GitOperationError) -> Self {
        Self::SendPatch { check, source: Box::new(source) }
    }
    pub fn apply_failed(check: bool, status: std::process::ExitStatus, stderr: String) -> Self {
        Self::ApplyFailed { check, status, stderr }
    }
    pub fn apply_offset(check: bool, stderr: String) -> Self {
        Self::ApplyOffset { check, stderr }
    }
    pub fn backup_repository_mismatch() -> Self {
        Self::BackupRepositoryMismatch
    }
}

fn apply_phase(check: bool) -> &'static str {
    if check { text::apply_precheck() } else { text::apply_write() }
}

impl From<RepositoryError> for GitOperationError {
    fn from(source: RepositoryError) -> Self {
        Self::Repository { source }
    }
}
impl From<GitIoError> for GitOperationError {
    fn from(source: GitIoError) -> Self {
        Self::Io { source }
    }
}
impl From<serde_json::Error> for GitOperationError {
    fn from(source: serde_json::Error) -> Self {
        Self::Serialize { source }
    }
}
impl From<std::time::SystemTimeError> for GitOperationError {
    fn from(source: std::time::SystemTimeError) -> Self {
        Self::Clock { source }
    }
}
impl From<PatchError> for GitOperationError {
    fn from(source: PatchError) -> Self {
        Self::Patch { source }
    }
}

fn offset_diagnostic(check: bool) -> &'static str {
    if check { text::offset_precheck() } else { text::offset_applied() }
}
