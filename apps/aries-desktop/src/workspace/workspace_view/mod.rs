use std::cell::Cell;
use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use agent_client_protocol::AcpAgentConfig;
use agent_client_protocol::v1::schema::{SessionId, SessionInfo};
use aries_init::GlobalContext;
use gpui_kit::assets::IconName;
use gpui_kit::base::GlobalState;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::{Dialog, DialogClose, DialogEntrance, DialogFooter, DialogId};
use gpui_kit::component::menu::{ContextMenuExt, PopupMenu, PopupMenuItem};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{
    ActiveTheme, Disableable, Icon, ResizableState, Sizable, TitleBar, WindowExt, h_resizable,
    resizable_panel, v_resizable,
};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tokio::runtime::Handle;

use crate::acp::Event;
use crate::i18n::workspace as text;
use crate::terminal::TerminalView;
use crate::workspace::extensions::ExtensionsView;
use crate::workspace::files::{CloseFile, FileActionEvent, FileTree, FileView, OpenFile, SaveFile};
use crate::workspace::git::diff_view::{DiffTargetChanged, GitDiffView};
use crate::workspace::settings::palette::Palette;
use crate::workspace::settings::{LoadedPreferences, Preferences, SettingsState};
use crate::workspace::usage::UsageView;
use crate::workspace::workspace_view::fps_counter::FpsCounter;
use crate::workspace::{SessionRenderMode, SessionView};
use crate::{
    CloseTab, CloseTerminal, NewSession, NewTerminal, NextTab, NextTerminal, OpenSettings,
    PreviousTab, PreviousTerminal, ShowFilesSidebar, ShowGitSidebar, ShowSessionsSidebar,
    SplitTabDown, SplitTabRight, ToggleSidebar, ToggleTerminal,
};

mod closable_tab;
mod file_operations;
mod file_tabs;
mod fps_counter;
mod layout;
mod pages;
mod pane;
mod render;
mod session_tabs;
mod sidebar;
mod surface;
mod tab;
mod tab_groups;
mod tab_ops;
mod tab_render;
mod tab_split;

pub use self::pane::Pane;
pub use self::tab::{DiffTab, FileTab, Tab, TabMeta, WorkspaceTab};
use self::tab_groups::{SplitSide, TabGroup, TabGroupId, TabGroups, TabNode};

pub enum FileTabAction {
    Retarget(OpenFile),
    Reload,
    Close,
}

impl FileTabAction {
    fn retarget(target: OpenFile) -> Self {
        Self::Retarget(target)
    }

    fn reload() -> Self {
        Self::Reload
    }

    fn close() -> Self {
        Self::Close
    }
}

#[derive(Clone, Copy)]
pub enum FileTabCommand {
    Search,
    CopyAll,
    Reload,
    CopyAbsolutePath,
    CopyRelativePath,
    Locate,
}

impl FileTabCommand {
    fn search() -> Self {
        Self::Search
    }

    fn copy_all() -> Self {
        Self::CopyAll
    }

    fn reload() -> Self {
        Self::Reload
    }

    fn copy_absolute_path() -> Self {
        Self::CopyAbsolutePath
    }

    fn copy_relative_path() -> Self {
        Self::CopyRelativePath
    }

    fn locate() -> Self {
        Self::Locate
    }
}

#[derive(Clone)]
pub struct DragTab {
    owner: WeakEntity<WorkspaceView>,
    id: usize,
    title: SharedString,
}

impl DragTab {
    fn new(owner: WeakEntity<WorkspaceView>, id: usize, title: SharedString) -> Self {
        Self { owner, id, title }
    }
}

impl Render for DragTab {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(rems(11.25))
            .h_7()
            .px_2()
            .flex()
            .items_center()
            .rounded(cx.theme().radius)
            .border_1()
            .border_color(cx.theme().primary)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .text_sm()
            .shadow_sm()
            .child(div().truncate().child(self.title.clone()))
    }
}

#[derive(Clone, Copy)]
pub enum TabCommand {
    Close(usize),
    CloseAll(usize),
    CloseOthers(usize),
}

impl TabCommand {
    fn close(id: usize) -> Self {
        Self::Close(id)
    }

    fn close_all(id: usize) -> Self {
        Self::CloseAll(id)
    }

    fn close_others(id: usize) -> Self {
        Self::CloseOthers(id)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum WorkspacePage {
    Settings,
    Extensions,
    Usage,
}

impl WorkspacePage {
    fn settings() -> Self {
        Self::Settings
    }

    fn extensions() -> Self {
        Self::Extensions
    }

    fn usage() -> Self {
        Self::Usage
    }

    fn title(self) -> &'static str {
        match self {
            Self::Settings => text::settings(),
            Self::Extensions => text::extensions(),
            Self::Usage => text::usage(),
        }
    }

    fn icon(self) -> IconName {
        match self {
            Self::Settings => IconName::Settings,
            Self::Extensions => IconName::Bot,
            Self::Usage => IconName::ChartNoAxesColumn,
        }
    }

    fn status(self) -> &'static str {
        match self {
            Self::Settings => text::preferences(),
            Self::Extensions => text::local_extensions(),
            Self::Usage => text::usage_statistics(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PendingFileOperation {
    Close(usize),
    Reload(usize),
    QuitFile(usize),
    Quit,
}

impl PendingFileOperation {
    fn close(id: usize) -> Self {
        Self::Close(id)
    }

    fn reload(id: usize) -> Self {
        Self::Reload(id)
    }

    fn quit_file(id: usize) -> Self {
        Self::QuitFile(id)
    }

    fn quit() -> Self {
        Self::Quit
    }

    fn tab_id(self) -> Option<usize> {
        match self {
            Self::Close(id) | Self::Reload(id) | Self::QuitFile(id) => Some(id),
            Self::Quit => None,
        }
    }
}

pub struct FileConfirmation {
    operation: PendingFileOperation,
    dialog_id: Option<DialogId>,
    saving_requested: bool,
}

impl FileConfirmation {
    fn new(operation: PendingFileOperation, dialog_id: DialogId) -> Self {
        Self { operation, dialog_id: Some(dialog_id), saving_requested: false }
    }
}

pub struct WorkspaceView {
    cwd: PathBuf,
    home_dir: PathBuf,
    backups_dir: PathBuf,
    window: AnyWindowHandle,
    sidebar_pane: Pane,
    file_tree: Entity<FileTree>,
    _file_subscription: Subscription,
    _file_action_subscription: Subscription,
    file_navigation_revision: u64,
    settings: Entity<SettingsState>,
    agent: AcpAgentConfig,
    sidebar: Entity<SessionView>,
    sidebar_visible: bool,
    sidebar_focus_handle: FocusHandle,
    sidebar_toggle_focus_handle: FocusHandle,
    sidebar_sessions_focus_handle: FocusHandle,
    layout: Entity<ResizableState>,
    _sidebar_subscription: Subscription,
    tabs: Vec<WorkspaceTab>,
    pending_file_operations: VecDeque<PendingFileOperation>,
    file_confirmation: Option<FileConfirmation>,
    file_operation_focus: Option<FocusHandle>,
    quit_discarded: HashSet<usize>,
    file_operation_wait: Option<Task<()>>,
    archived_tabs: Vec<Tab<SessionView>>,
    background_tabs: Vec<Tab<SessionView>>,
    tab_groups: TabGroups,
    next_id: usize,
    tab_dragging: Rc<Cell<bool>>,
    _tab_drag_keys: Subscription,
    _tab_drag_activation: Subscription,
    fps_counter: Entity<FpsCounter>,
    focus_handle: FocusHandle,
    terminals: Vec<Entity<TerminalView>>,
    active_terminal: Option<EntityId>,
    terminal_visible: bool,
    terminal_zoomed: bool,
    terminal_layout: Entity<ResizableState>,
    terminal_tab_scroll: ScrollHandle,
    terminal_previous_focus: Option<FocusHandle>,
    usage: Entity<UsageView>,
    extensions: Entity<ExtensionsView>,
}

impl fmt::Debug for WorkspaceView {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WorkspaceView")
            .field("cwd", &self.cwd)
            .field("tabs", &self.tabs.len())
            .field("active", &self.active_id())
            .finish_non_exhaustive()
    }
}

impl WorkspaceView {
    pub fn new(
        cwd: impl Into<PathBuf>,
        context: GlobalContext,
        runtime: Handle,
        agent: AcpAgentConfig,
        preferences: LoadedPreferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let cwd = cwd.into();
        let host = cx.weak_entity();
        let root_dir = context.root_dir();
        let backups_dir = root_dir.join("diff-backups");
        let settings =
            cx.new(|cx| SettingsState::new(root_dir, preferences, runtime, host, window, cx));
        let sidebar = Self::create_chat_view(
            &cwd,
            &agent,
            &backups_dir,
            SessionRenderMode::Sidebar,
            window,
            cx,
        );
        let sidebar_subscription = Self::observe_tab(&sidebar, window, cx);
        let file_tree = cx.new(|cx| FileTree::new(cwd.clone(), window, cx));
        let file_subscription =
            cx.subscribe_in(&file_tree, window, |this, _, event: &OpenFile, window, cx| {
                this.open_file(event.clone(), window, cx);
            });
        let file_action_subscription =
            cx.subscribe_in(&file_tree, window, |_, _, event: &FileActionEvent, window, cx| {
                let event = event.clone();
                cx.defer_in(window, move |this, window, cx| {
                    this.on_file_action(event, window, cx);
                });
            });
        let usage = cx.new(|cx| UsageView::new(window, cx));
        let extensions = cx.new(|cx| ExtensionsView::new(root_dir.to_path_buf(), cx));
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);
        let tab_dragging = Rc::new(Cell::new(false));
        let window_id = window.window_handle().window_id();
        let tab_drag_keys = cx.intercept_keystrokes({
            let tab_dragging = tab_dragging.clone();
            move |event, window, cx| {
                if window.window_handle().window_id() == window_id
                    && event.keystroke.key == "escape"
                    && tab_dragging.replace(false)
                    && cx.stop_active_drag(window)
                {
                    cx.stop_propagation();
                }
            }
        });
        let tab_drag_activation = cx.observe_window_activation(window, |this, window, cx| {
            if !window.is_window_active() && this.tab_dragging.replace(false) {
                cx.stop_active_drag(window);
            }
        });
        Self {
            cwd,
            home_dir: context.home_dir().to_owned(),
            backups_dir,
            window: window.window_handle(),
            sidebar_pane: Pane::sessions(),
            file_tree,
            _file_subscription: file_subscription,
            _file_action_subscription: file_action_subscription,
            file_navigation_revision: 0,
            settings,
            agent,
            sidebar,
            sidebar_visible: true,
            sidebar_focus_handle: cx.focus_handle(),
            sidebar_toggle_focus_handle: cx.focus_handle().tab_stop(true),
            sidebar_sessions_focus_handle: cx.focus_handle().tab_stop(true),
            layout: cx.new(|_| ResizableState::default()),
            _sidebar_subscription: sidebar_subscription,
            tabs: Vec::new(),
            pending_file_operations: VecDeque::new(),
            file_confirmation: None,
            file_operation_focus: None,
            quit_discarded: HashSet::new(),
            file_operation_wait: None,
            archived_tabs: Vec::new(),
            background_tabs: Vec::new(),
            tab_groups: TabGroups::new(window, cx),
            next_id: 0,
            tab_dragging,
            _tab_drag_keys: tab_drag_keys,
            _tab_drag_activation: tab_drag_activation,
            fps_counter: cx.new(|cx| FpsCounter::new(window, cx)),
            focus_handle,
            terminals: Vec::new(),
            active_terminal: None,
            terminal_visible: false,
            terminal_zoomed: false,
            terminal_layout: cx.new(|_| ResizableState::default()),
            terminal_tab_scroll: ScrollHandle::new(),
            terminal_previous_focus: None,
            usage,
            extensions,
        }
    }
}
