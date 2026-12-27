use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::component::diff::{DiffLinePosition, DiffLineRange, DiffMode, DiffState};
use gpui_kit::component::input::InputState;
use gpui_kit::{
    App, AppContext, AsyncWindowContext, Context, Entity, EventEmitter, FocusHandle, Focusable,
    Subscription, Task, WeakEntity, Window,
};

use self::continuous::{ContinuousDiff, ContinuousSelection};
use self::overview::UnifiedOverview;
use crate::workspace::SessionView;
use crate::workspace::git::diff_operations::DiscardBackupEntry;
use crate::workspace::git::diff_patch::{DiffPatch, PatchScope};
use crate::workspace::git::repository::{ChangeGroup, GitInfo};

mod continuous;
mod header;
mod load;
mod open_source;
mod overview;
mod render;
mod toolbar;
mod tools;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffTarget {
    path: PathBuf,
    group: ChangeGroup,
}

impl DiffTarget {
    fn new(path: impl Into<PathBuf>, group: ChangeGroup) -> Self {
        Self { path: path.into(), group }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn group(&self) -> ChangeGroup {
        self.group
    }
}

pub struct StageNavigation {
    target: DiffTarget,
    revision: u64,
    index: usize,
}

impl StageNavigation {
    fn new(target: DiffTarget, revision: u64, index: usize) -> Self {
        Self { target, revision, index }
    }
}

pub struct DiffTargetChanged;

impl DiffTargetChanged {
    fn new() -> Self {
        Self
    }
}

pub struct GitDiffView {
    owner: WeakEntity<SessionView>,
    directory: PathBuf,
    backups_dir: PathBuf,
    target: Option<DiffTarget>,
    targets: Vec<DiffTarget>,
    state: Entity<DiffState>,
    window: Option<AsyncWindowContext>,
    continuous: Option<(Entity<ContinuousDiff>, Subscription)>,
    overview: Option<Arc<UnifiedOverview>>,
    preferred_mode: DiffMode,
    patch: Arc<String>,
    display_patch: Arc<String>,
    error: Option<String>,
    model: Option<Arc<DiffPatch>>,
    tool_error: Option<String>,
    selected_scope: Option<PatchScope>,
    selection_snapshot: Option<DiffLineRange>,
    selected_count: usize,
    current_block: Option<usize>,
    location: Option<DiffLinePosition>,
    search_input: Option<Entity<InputState>>,
    search_subscription: Option<Subscription>,
    search_open: bool,
    search_revision: u64,
    search_task: Option<Task<()>>,
    search_loading: bool,
    matches: Vec<DiffLinePosition>,
    match_index: Option<usize>,
    backups: Vec<DiscardBackupEntry>,
    backup_task: Option<Task<()>>,
    loading: bool,
    spinner: bool,
    pending: bool,
    revision: u64,
    task: Option<Task<()>>,
    previous_focus: Option<FocusHandle>,
    _subscription: Subscription,
}

impl EventEmitter<DiffTargetChanged> for GitDiffView {}

impl GitDiffView {
    pub fn new(
        owner: WeakEntity<SessionView>,
        directory: impl Into<PathBuf>,
        backups_dir: impl Into<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Self {
        let directory = directory.into();
        let backups_dir = backups_dir.into();
        let state = cx.new(|cx| DiffState::new(Vec::new(), cx).with_context_lines(None));
        let subscription = cx.observe(&state, |this, _, cx| {
            this.selection_changed(cx);
            cx.notify();
        });
        Self {
            owner,
            directory,
            backups_dir,
            target: None,
            targets: Vec::new(),
            state,
            window: None,
            continuous: None,
            overview: None,
            preferred_mode: DiffMode::Split,
            patch: Arc::new(String::new()),
            display_patch: Arc::new(String::new()),
            error: None,
            model: None,
            tool_error: None,
            selected_scope: None,
            selection_snapshot: None,
            selected_count: 0,
            current_block: None,
            location: None,
            search_input: None,
            search_subscription: None,
            search_open: false,
            search_revision: 0,
            search_task: None,
            search_loading: false,
            matches: Vec::new(),
            match_index: None,
            backups: Vec::new(),
            backup_task: None,
            loading: false,
            spinner: false,
            pending: false,
            revision: 0,
            task: None,
            previous_focus: None,
            _subscription: subscription,
        }
    }

    pub fn is_open(&self) -> bool {
        self.target.is_some()
    }

    pub fn target(&self) -> Option<&DiffTarget> {
        self.target.as_ref()
    }

    fn split(&self) -> Option<&Entity<ContinuousDiff>> {
        self.continuous
            .as_ref()
            .filter(|_| self.preferred_mode == DiffMode::Split)
            .map(|(view, _)| view)
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        let focus = self
            .split()
            .map_or_else(|| self.state.focus_handle(cx), |split| split.focus_handle(cx));
        focus.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.state.focus_handle(cx).is_focused(window)
            || self.split().is_some_and(|split| split.read(cx).is_focused(window, cx))
    }

    pub fn is_selected(&self, path: impl AsRef<Path>, group: ChangeGroup) -> bool {
        let path = path.as_ref();
        self.target.as_ref().is_some_and(|target| target.path == path && target.group == group)
    }

    pub fn set_directory(&mut self, directory: impl AsRef<Path>, cx: &mut Context<Self>) {
        let directory = directory.as_ref();
        if self.directory == directory {
            return;
        }
        self.directory = directory.to_owned();
        let was_open = self.is_open();
        self.target = None;
        self.targets.clear();
        self.previous_focus = None;
        self.reset(cx);
        if was_open {
            cx.emit(DiffTargetChanged::new());
        }
    }

    pub fn open(
        &mut self,
        path: impl AsRef<Path>,
        group: ChangeGroup,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = path.as_ref();
        if !self.is_open() {
            self.previous_focus = window.focused(cx);
        }
        let target = (!self.is_selected(path, group)).then(|| DiffTarget::new(path, group));
        self.open_target(target, window, cx);
        self.focus(window, cx);
    }

    fn open_target(
        &mut self,
        target: Option<DiffTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.window = Some(window.to_async(cx));
        if let Some(target) = target {
            self.target = Some(target);
            self.reset(cx);
            self.load_backups(window, cx);
            cx.emit(DiffTargetChanged::new());
        }
        self.initialize_search(window, cx);
        self.refresh(cx);
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.revision += 1;
        self.task = None;
        self.loading = false;
        self.spinner = false;
        self.pending = false;
        self.patch = Arc::new(String::new());
        self.display_patch = Arc::new(String::new());
        self.error = None;
        self.continuous = None;
        self.overview = None;
        self.reset_tools();
        self.state.update(cx, |state, cx| state.set_files(Vec::new(), cx));
        cx.notify();
    }

    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.target = None;
        self.reset(cx);
        cx.emit(DiffTargetChanged::new());
        if let Some(focus) = self.previous_focus.take() {
            window.focus(&focus, cx);
        }
    }

    pub fn set_targets(&mut self, info: Option<&GitInfo>, cx: &mut Context<Self>) {
        let files = info.and_then(GitInfo::changed_files).unwrap_or_default();
        let targets = [ChangeGroup::Staged, ChangeGroup::Unstaged]
            .into_iter()
            .flat_map(|group| {
                files.iter().filter_map(move |file| {
                    file.change(group).map(|change| DiffTarget::new(change.path(), group))
                })
            })
            .collect::<Vec<_>>();
        if self.targets != targets {
            self.targets = targets;
            cx.notify();
        }
    }

    pub fn stage_navigation(&self, path: impl AsRef<Path>) -> Option<StageNavigation> {
        let path = path.as_ref();
        let target = self.target.as_ref()?;
        if target.group != ChangeGroup::Unstaged || target.path != path {
            return None;
        }
        let index = self.group_targets(target.group).position(|candidate| candidate == target)?;
        Some(StageNavigation::new(target.clone(), self.revision, index))
    }

    pub fn advance_after_stage(
        &mut self,
        navigation: StageNavigation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.revision != navigation.revision
            || self.target.as_ref() != Some(&navigation.target)
            || self.targets.contains(&navigation.target)
        {
            return;
        }
        let next = self
            .group_targets(ChangeGroup::Unstaged)
            .nth(navigation.index)
            .or_else(|| self.group_targets(ChangeGroup::Unstaged).last())
            .cloned();
        if let Some(target) = next {
            let target = (!self.is_selected(target.path(), target.group())).then_some(target);
            self.open_target(target, window, cx);
        }
    }

    pub fn group_targets(&self, group: ChangeGroup) -> impl Iterator<Item = &DiffTarget> {
        self.targets.iter().filter(move |target| target.group == group)
    }

    fn sync_split_context(&self, cx: &mut App) {
        if let Some(split) = self.split() {
            let lines = self.state.read(cx).context_lines();
            split.update(cx, |split, cx| split.set_context(lines, cx));
        }
    }

    fn highlight_split_matches(&self, cx: &mut App) {
        if let Some(split) = self.split() {
            let active = self.match_index.and_then(|index| self.matches.get(index));
            split.update(cx, |split, cx| split.highlight_matches(&self.matches, active, cx));
        }
    }

    fn reveal_position(&self, position: DiffLinePosition, cx: &mut Context<Self>) {
        if let Some(split) = self.split() {
            split.update(cx, |split, cx| split.reveal(&position, cx));
        } else {
            self.state.update(cx, |state, cx| state.scroll_to_line(position, cx));
        }
    }

    fn set_split_selection(
        &mut self,
        selection: Option<&ContinuousSelection>,
        cx: &mut Context<Self>,
    ) {
        self.update_line_selection(selection.and_then(ContinuousSelection::lines).cloned(), cx);
        if let Some(selection) = selection {
            self.set_location(selection.position().clone(), cx);
        } else {
            self.current_block = None;
            self.location = None;
            cx.notify();
        }
    }

    pub fn set_mode(&mut self, mode: DiffMode, window: &mut Window, cx: &mut Context<Self>) {
        if self.continuous.is_none() || self.preferred_mode == mode {
            return;
        }
        self.preferred_mode = mode;
        self.state.update(cx, |state, cx| state.set_selected_lines(None, cx));
        self.update_line_selection(None, cx);
        self.sync_split_context(cx);
        self.highlight_split_matches(cx);
        if let Some(position) = self.location.clone() {
            self.reveal_position(position, cx);
        }
        self.focus(window, cx);
        cx.notify();
    }
}
