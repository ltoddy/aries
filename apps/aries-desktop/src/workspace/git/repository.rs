use std::collections::BTreeMap;
use std::fmt::{Display, Formatter, Result as FmtResult};
use std::path::{Path, PathBuf};

use git2::{Diff, DiffFindOptions, DiffOptions, Patch, Repository, Status, StatusOptions};
use gpui_kit::assets::IconName;
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;

use crate::workspace::files::EntryGitStatus;
use crate::workspace::git::error::RepositoryError;
use crate::workspace::git::index::IndexAction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeGroup {
    Staged,
    Unstaged,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    path: PathBuf,
    status: Status,
    lines: LineChanges,
}

impl FileChange {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn lines(&self) -> LineChanges {
        self.lines
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineChanges {
    Text { added: usize, deleted: usize },
    Binary,
    Unavailable,
}

pub const PATCH_CONTEXT_LINES: u32 = 3;

fn read_diff(
    repository: &Repository,
    group: ChangeGroup,
    context_lines: u32,
) -> Result<Diff<'_>, git2::Error> {
    let mut options = DiffOptions::new();
    options
        .context_lines(context_lines)
        .update_index(false)
        .include_untracked(true)
        .recurse_untracked_dirs(true)
        .show_untracked_content(true);
    let mut diff = match group {
        ChangeGroup::Staged => {
            let tree = match repository.head() {
                Ok(head) => Some(head.peel_to_tree()?),
                Err(error) if error.code() == git2::ErrorCode::UnbornBranch => None,
                Err(error) => return Err(error),
            };
            repository.diff_tree_to_index(tree.as_ref(), None, Some(&mut options))?
        },
        ChangeGroup::Unstaged => repository.diff_index_to_workdir(None, Some(&mut options))?,
    };
    let mut find = DiffFindOptions::new();
    find.renames(true).for_untracked(true);
    diff.find_similar(Some(&mut find))?;
    Ok(diff)
}

pub fn read_file_diff(
    cwd: &Path,
    path: &Path,
    group: ChangeGroup,
    context_lines: u32,
) -> Result<String, RepositoryError> {
    let repository = Repository::discover(cwd)
        .map_err(|source| RepositoryError::git("discovering Git repository", cwd, source))?;
    let diff = read_diff(&repository, group, context_lines)
        .map_err(|source| RepositoryError::git("reading Git diff", cwd, source))?;
    let mut output = Vec::new();
    for (ix, delta) in diff.deltas().enumerate() {
        if delta.old_file().path() != Some(path) && delta.new_file().path() != Some(path) {
            continue;
        }
        let mut patch = Patch::from_diff(&diff, ix)
            .map_err(|source| RepositoryError::git("reading Git patch", path, source))?
            .ok_or_else(|| RepositoryError::patch_unavailable(path))?;
        let buffer = patch
            .to_buf()
            .map_err(|source| RepositoryError::git("serializing Git patch", path, source))?;
        output.extend_from_slice(&buffer);
    }
    Ok(String::from_utf8_lossy(&output).into_owned())
}

fn read_line_changes(
    repository: &Repository,
    group: ChangeGroup,
) -> Result<BTreeMap<PathBuf, LineChanges>, git2::Error> {
    let diff = read_diff(repository, group, PATCH_CONTEXT_LINES)?;
    let mut changes = BTreeMap::new();
    for ix in 0..diff.deltas().len() {
        let lines = match Patch::from_diff(&diff, ix) {
            Ok(Some(patch)) if patch.delta().flags().is_binary() => LineChanges::Binary,
            Ok(Some(patch)) => match patch.line_stats() {
                Ok((_, added, deleted)) => LineChanges::Text { added, deleted },
                Err(_) => LineChanges::Unavailable,
            },
            Ok(None) => {
                if diff.get_delta(ix).is_some_and(|delta| delta.flags().is_binary()) {
                    LineChanges::Binary
                } else {
                    LineChanges::Text { added: 0, deleted: 0 }
                }
            },
            Err(_) => LineChanges::Unavailable,
        };
        if let Some(delta) = diff.get_delta(ix) {
            for path in [delta.old_file().path(), delta.new_file().path()].into_iter().flatten() {
                changes.insert(path.to_owned(), lines);
            }
        }
    }
    Ok(changes)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusKind {
    Conflicted,
    Renamed,
    Deleted,
    Untracked,
    Added,
    TypeChanged,
    Modified,
}

impl StatusKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Conflicted => EntryGitStatus::conflicted(),
            Self::Renamed => EntryGitStatus::renamed(),
            Self::Deleted => EntryGitStatus::deleted(),
            Self::Untracked => EntryGitStatus::untracked(),
            Self::Added => EntryGitStatus::added(),
            Self::TypeChanged => EntryGitStatus::type_changed(),
            Self::Modified => EntryGitStatus::modified(),
        }
        .label()
    }
}

impl Display for StatusKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        formatter.write_str(self.label())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedFile {
    path: String,
    status: Status,
    staged: Option<FileChange>,
    unstaged: Option<FileChange>,
}

impl ChangedFile {
    pub fn status_kind(status: Status) -> StatusKind {
        if status.is_conflicted() {
            StatusKind::Conflicted
        } else if status.intersects(Status::INDEX_RENAMED | Status::WT_RENAMED) {
            StatusKind::Renamed
        } else if status.intersects(Status::INDEX_DELETED | Status::WT_DELETED) {
            StatusKind::Deleted
        } else if status.is_wt_new() {
            StatusKind::Untracked
        } else if status.is_index_new() {
            StatusKind::Added
        } else if status.intersects(Status::INDEX_TYPECHANGE | Status::WT_TYPECHANGE) {
            StatusKind::TypeChanged
        } else {
            StatusKind::Modified
        }
    }

    pub fn change(&self, group: ChangeGroup) -> Option<&FileChange> {
        match group {
            ChangeGroup::Staged => self.staged.as_ref(),
            ChangeGroup::Unstaged => self.unstaged.as_ref(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitSummary {
    branch: String,
    file_count: Option<usize>,
}

impl Display for GitSummary {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> FmtResult {
        let branch = &self.branch;
        match self.file_count {
            Some(0) => write!(formatter, "{branch} · 工作区干净"),
            Some(count) => write!(formatter, "{branch} · {count} 个文件变更"),
            None => write!(formatter, "{branch} · 无法读取变更"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitInfo {
    branch: String,
    changed_files: Option<Vec<ChangedFile>>,
}

impl GitInfo {
    pub fn read(cwd: impl AsRef<Path>) -> Result<Option<Self>, RepositoryError> {
        let cwd = cwd.as_ref();
        let repository = match Repository::discover(cwd) {
            Ok(repository) => repository,
            Err(error) if error.code() == git2::ErrorCode::NotFound => return Ok(None),
            Err(error) => {
                return Err(RepositoryError::git("discovering Git repository", cwd, error));
            },
        };
        let head = repository
            .find_reference("HEAD")
            .map_err(|source| RepositoryError::git("reading HEAD reference", cwd, source))?;
        let branch = match head
            .symbolic_target()
            .map_err(|source| RepositoryError::git("reading HEAD symbolic target", cwd, source))?
        {
            Some(target) => target.strip_prefix("refs/heads/").unwrap_or(target).to_owned(),
            None => {
                format!(
                    "游离 HEAD · {}",
                    &head.target().ok_or_else(RepositoryError::head_target_missing)?.to_string()
                        [..7]
                )
            },
        };
        let mut options = StatusOptions::new();
        options
            .update_index(false)
            .include_untracked(true)
            .recurse_untracked_dirs(true)
            .renames_head_to_index(true)
            .renames_index_to_workdir(true);
        let staged_lines = read_line_changes(&repository, ChangeGroup::Staged).ok();
        let unstaged_lines = read_line_changes(&repository, ChangeGroup::Unstaged).ok();
        let changed_files = Some({
            let statuses = repository
                .statuses(Some(&mut options))
                .map_err(|source| RepositoryError::git("reading Git status", cwd, source))?;
            let mut files: Vec<_> = statuses
                .iter()
                .map(|entry| {
                    let staged_flags = Status::INDEX_NEW
                        | Status::INDEX_MODIFIED
                        | Status::INDEX_DELETED
                        | Status::INDEX_RENAMED
                        | Status::INDEX_TYPECHANGE;
                    let unstaged_flags = Status::WT_NEW
                        | Status::WT_MODIFIED
                        | Status::WT_DELETED
                        | Status::WT_RENAMED
                        | Status::WT_TYPECHANGE
                        | Status::CONFLICTED;
                    let change =
                        |delta: git2::DiffDelta<'_>,
                         status: Status,
                         lines: Option<&BTreeMap<PathBuf, LineChanges>>| {
                            delta.new_file().path().or_else(|| delta.old_file().path()).map(
                                |path| FileChange {
                                    path: path.to_owned(),
                                    status,
                                    lines: if status.is_conflicted() {
                                        LineChanges::Unavailable
                                    } else {
                                        lines
                                            .and_then(|lines| lines.get(path))
                                            .copied()
                                            .unwrap_or(LineChanges::Unavailable)
                                    },
                                },
                            )
                        };
                    ChangedFile {
                        path: String::from_utf8_lossy(entry.path_bytes()).into_owned(),
                        status: entry.status(),
                        staged: entry.head_to_index().and_then(|delta| {
                            change(
                                delta,
                                entry.status() & (staged_flags | Status::CONFLICTED),
                                staged_lines.as_ref(),
                            )
                        }),
                        unstaged: entry.index_to_workdir().and_then(|delta| {
                            change(delta, entry.status() & unstaged_flags, unstaged_lines.as_ref())
                        }),
                    }
                })
                .collect();
            files.sort_by(|left, right| left.path.cmp(&right.path));
            files
        });
        Ok(Some(Self { branch, changed_files }))
    }

    pub fn branch(&self) -> &str {
        &self.branch
    }

    pub fn changed_files(&self) -> Option<&[ChangedFile]> {
        self.changed_files.as_deref()
    }

    pub fn summary_state(&self) -> GitSummary {
        GitSummary {
            branch: self.branch.clone(),
            file_count: self.changed_files.as_ref().map(Vec::len),
        }
    }

    pub fn summary(&self) -> String {
        self.summary_state().to_string()
    }
}

impl ChangeGroup {
    pub fn id(self) -> &'static str {
        match self {
            Self::Staged => "git-staged",
            Self::Unstaged => "git-unstaged",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Staged => "已暂存",
            Self::Unstaged => "未暂存",
        }
    }

    pub fn action(self) -> IndexAction {
        match self {
            Self::Staged => IndexAction::Unstage,
            Self::Unstaged => IndexAction::Stage,
        }
    }
}

impl LineChanges {
    pub fn render(self, cx: &App) -> AnyElement {
        let row = div().id("line-changes").flex_shrink_0().flex().items_center().gap_1().text_xs();
        match self {
            Self::Text { added, deleted } => row
                .aria_label(format!("新增 {added} 行，删除 {deleted} 行"))
                .child(div().text_color(cx.theme().success).child(format!("+{added}")))
                .child(div().text_color(cx.theme().danger).child(format!("−{deleted}"))),
            Self::Binary => row.text_color(cx.theme().muted_foreground).child("二进制"),
            Self::Unavailable => row.text_color(cx.theme().muted_foreground).child("统计不可用"),
        }
        .into_any_element()
    }
}

impl ChangedFile {
    pub fn status_icon(status: Status) -> IconName {
        match Self::status_kind(status) {
            StatusKind::Conflicted => IconName::FileExclamationPoint,
            StatusKind::Renamed => IconName::FileOutput,
            StatusKind::Deleted => IconName::FileMinus,
            StatusKind::Untracked => IconName::FileQuestionMark,
            StatusKind::Added => IconName::FilePlusCorner,
            StatusKind::TypeChanged => IconName::FileType,
            StatusKind::Modified => IconName::FilePen,
        }
    }
}
