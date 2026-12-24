use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariant, ButtonVariants};
use gpui_kit::component::diff::{DiffDecoration, DiffLinePosition, DiffLineRange, DiffSide};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::*;
use thiserror::Error;

use crate::error::{details, log, report};
use crate::i18n::tools as text;
use crate::workspace::git::diff_operations::{DiffAction, DiffRequest, DiscardBackup};
use crate::workspace::git::diff_patch::{
    ChangeBlock, DiffPatch, LineEndpoint, LineSelection, PatchError, PatchScope, SourceSide,
};
use crate::workspace::git::diff_view::{DiffTarget, GitDiffView};
use crate::workspace::git::repository::ChangeGroup;

mod render;
mod search;
mod selection;

type Result<T> = std::result::Result<T, ToolError>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToolScope {
    File,
    Block,
    Lines,
}

impl ToolScope {
    fn file() -> Self {
        Self::File
    }
    fn block() -> Self {
        Self::Block
    }
    fn lines() -> Self {
        Self::Lines
    }
    fn label(self) -> &'static str {
        match self {
            Self::File => text::entire_file(),
            Self::Block => text::current_block(),
            Self::Lines => text::selected_lines(),
        }
    }
}

#[derive(Clone)]
pub struct ToolSnapshot {
    directory: PathBuf,
    target: Option<DiffTarget>,
    revision: u64,
    patch: Arc<String>,
    range: Option<DiffLineRange>,
    block: Option<usize>,
    location: Option<DiffLinePosition>,
    available: [bool; 3],
}

impl ToolSnapshot {
    fn new(view: &GitDiffView) -> Self {
        Self {
            directory: view.directory.clone(),
            target: view.target.clone(),
            revision: view.revision,
            patch: view.patch.clone(),
            range: view.selection_snapshot.clone(),
            block: view.current_block,
            location: view.location.clone(),
            available: [
                view.scope_available(ToolScope::file()),
                view.scope_available(ToolScope::block()),
                view.scope_available(ToolScope::lines()),
            ],
        }
    }

    fn scope_available(&self, scope: ToolScope) -> bool {
        self.available[match scope {
            ToolScope::File => 0,
            ToolScope::Block => 1,
            ToolScope::Lines => 2,
        }]
    }

    pub fn is_current(&self, view: &GitDiffView) -> bool {
        self.resolve(&view.directory, view.target.as_ref(), view.revision, &view.patch, || ())
            .is_some()
    }

    fn resolve<T>(
        &self,
        directory: impl AsRef<Path>,
        target: Option<&DiffTarget>,
        revision: u64,
        patch: &Arc<String>,
        resolve: impl FnOnce() -> T,
    ) -> Option<T> {
        let directory = directory.as_ref();
        resolve_tool_snapshot(
            (&self.directory, self.target.as_ref(), self.revision, &self.patch),
            (directory, target, revision, patch),
            resolve,
        )
    }
}

type ToolIdentity<'a, Target> = (&'a Path, Option<&'a Target>, u64, &'a Arc<String>);

fn resolve_tool_snapshot<Target: PartialEq, T>(
    (directory, target, revision, patch): ToolIdentity<'_, Target>,
    (current_directory, current_target, current_revision, current_patch): ToolIdentity<'_, Target>,
    resolve: impl FnOnce() -> T,
) -> Option<T> {
    (directory == current_directory
        && target == current_target
        && revision == current_revision
        && Arc::ptr_eq(patch, current_patch))
    .then(resolve)
}

impl GitDiffView {
    pub fn tool_snapshot(&self) -> ToolSnapshot {
        ToolSnapshot::new(self)
    }

    pub fn restore_tool_snapshot(
        &mut self,
        snapshot: &ToolSnapshot,
        cx: &mut Context<Self>,
    ) -> bool {
        if !snapshot.is_current(self) {
            return false;
        }
        if self.split().is_none() {
            self.state.update(cx, |state, cx| state.set_selected_lines(snapshot.range.clone(), cx));
        }
        self.update_line_selection(snapshot.range.clone(), cx);
        self.current_block = snapshot.block;
        self.location = snapshot.location.clone();
        cx.notify();
        true
    }

    pub fn reset_tools(&mut self) {
        self.model = None;
        self.tool_error = None;
        self.selected_scope = None;
        self.selection_snapshot = None;
        self.selected_count = 0;
        self.current_block = None;
        self.location = None;
        self.search_open = false;
        self.clear_search_results();
        self.backups.clear();
        self.backup_task = None;
    }

    fn clear_search_results(&mut self) {
        self.search_revision = self.search_revision.wrapping_add(1);
        self.search_task = None;
        self.search_loading = false;
        self.matches.clear();
        self.match_index = None;
    }

    pub fn load_backups(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open() {
            return;
        }
        let directory = self.directory.clone();
        let backups_dir = self.backups_dir.clone();
        let revision = self.revision;
        self.backup_task = Some(cx.spawn_in(window, async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { DiscardBackup::entries(&backups_dir, &directory) })
                .await;
            let _ = view.update_in(cx, |this, window, cx| {
                if this.revision != revision {
                    return;
                }
                match result {
                    Ok((backups, errors)) => {
                        this.backups = backups;
                        if !errors.is_empty() {
                            this.tool_error = Some(text::backup_read_errors(
                                errors
                                    .iter()
                                    .map(|error| details(error))
                                    .collect::<Vec<_>>()
                                    .join("\n"),
                            ));
                            if let Some(error) = errors.first() {
                                report(
                                    text::unreadable_backups(errors.len()).into(),
                                    error,
                                    window,
                                    cx,
                                );
                            }
                            for error in errors.iter().skip(1) {
                                log(text::some_backups_failed(), error);
                            }
                        }
                    },
                    Err(error) => {
                        this.tool_error = Some(text::load_backups_error(details(&error)));
                        report(text::load_backups_failed().into(), &error, window, cx);
                    },
                }
                cx.notify();
            });
        }));
    }
}

fn endpoint(side: DiffSide, line: usize) -> Result<LineEndpoint> {
    Ok(LineEndpoint::new(
        match side {
            DiffSide::Original => SourceSide::original(),
            DiffSide::Modified => SourceSide::modified(),
        },
        u32::try_from(line).map_err(|source| ToolError::line_number(line, source))?,
    )?)
}

fn action_label(action: DiffAction) -> &'static str {
    match action {
        DiffAction::Stage => text::stage_block(),
        DiffAction::Unstage => text::unstage_block(),
        DiffAction::Discard => text::discard_block(),
    }
}

pub fn change_action<'a>(
    model: &'a DiffPatch,
    group: ChangeGroup,
    position: &DiffLinePosition,
) -> Option<(&'a ChangeBlock, DiffAction)> {
    model.blocks().iter().find_map(|block| Some((block, block_action(block, group, position)?)))
}

fn block_action(
    block: &ChangeBlock,
    group: ChangeGroup,
    position: &DiffLinePosition,
) -> Option<DiffAction> {
    let line = u32::try_from(position.line()).ok()?;
    let apply = match group {
        ChangeGroup::Staged => DiffAction::unstage(),
        ChangeGroup::Unstaged => DiffAction::stage(),
    };
    match position.side() {
        DiffSide::Modified => (block.modified() == Some(line)).then_some(apply),
        DiffSide::Original if group == ChangeGroup::Unstaged && block.modified().is_some() => {
            (block.original() == Some(line)).then_some(DiffAction::discard())
        },
        DiffSide::Original => {
            (block.modified().is_none() && block.original() == Some(line)).then_some(apply)
        },
    }
}

fn dispatch_change(
    owner: WeakEntity<crate::workspace::SessionView>,
    request: DiffRequest,
    window: &mut Window,
    cx: &mut App,
) {
    window.defer(cx, move |window, cx| {
        let _ = owner.update(cx, |session, cx| {
            session.with_git_panel(|panel| panel.change_diff(request, window, cx))
        });
    });
}

#[derive(Debug, Error)]
enum ToolError {
    #[error(transparent)]
    Patch { source: PatchError },
    #[error("{}", text::line_out_of_range(line))]
    LineNumber { line: usize, source: std::num::TryFromIntError },
}

impl ToolError {
    fn line_number(line: usize, source: std::num::TryFromIntError) -> Self {
        Self::LineNumber { line, source }
    }
}

impl From<PatchError> for ToolError {
    fn from(source: PatchError) -> Self {
        Self::Patch { source }
    }
}
