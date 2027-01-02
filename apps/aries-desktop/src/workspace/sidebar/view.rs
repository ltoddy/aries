use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use agent_client_protocol::v1::schema::{SessionId, SessionInfo};
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::session::ExecutionState;
use crate::workspace::session::model::SessionList;
use crate::workspace::settings::SettingsButton;
use crate::workspace::settings::palette::Palette;
use crate::workspace::sidebar::footer::SidebarFooter;
use crate::workspace::sidebar::list::SessionListView;
use crate::workspace::sidebar::motion::SidebarMotion;
use crate::workspace::{SessionView, WorkspaceView};

pub const SESSION_LIMIT: usize = 8;

pub struct Sidebar {
    list: SessionList,
    motion: SidebarMotion,
    scroll: ScrollHandle,
    anchor: ScrollAnchor,
    session_states: HashMap<SessionId, ExecutionState>,
    created_session: Option<SessionInfo>,
    expanded_sessions: HashSet<PathBuf>,
    playground_dir: Option<PathBuf>,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self::new()
    }
}

impl Sidebar {
    pub fn new() -> Self {
        let scroll = ScrollHandle::new();
        let anchor = ScrollAnchor::for_handle(scroll.clone());
        Self {
            list: SessionList::default(),
            motion: SidebarMotion::new(),
            scroll,
            anchor,
            session_states: HashMap::new(),
            created_session: None,
            expanded_sessions: HashSet::new(),
            playground_dir: None,
        }
    }
    pub fn set_playground_dir(&mut self, directory: impl Into<PathBuf>) {
        self.playground_dir = Some(directory.into());
    }
    pub fn is_playground(&self, cwd: &Path) -> bool {
        self.playground_dir.as_deref() == Some(cwd)
    }
    pub fn toggle_archived(&mut self) {
        self.list.toggle_archived();
        self.motion.clear_rows();
    }
    pub fn scroll(&self) -> &ScrollHandle {
        &self.scroll
    }
    pub fn anchor(&self) -> &ScrollAnchor {
        &self.anchor
    }
    pub fn list(&self) -> &SessionList {
        &self.list
    }
    pub fn list_mut(&mut self) -> &mut SessionList {
        &mut self.list
    }
    pub fn motion(&self) -> &SidebarMotion {
        &self.motion
    }
    pub fn motion_mut(&mut self) -> &mut SidebarMotion {
        &mut self.motion
    }
    pub fn session_state(&self, id: &SessionId) -> Option<ExecutionState> {
        self.session_states.get(id).copied()
    }
    pub fn sync_session_states(
        &mut self,
        states: HashMap<SessionId, ExecutionState>,
        cx: &mut Context<SessionView>,
    ) {
        if self.session_states != states {
            self.session_states = states;
            cx.notify();
        }
    }
    pub fn set_created_session(&mut self, session: SessionInfo) {
        self.created_session = Some(session);
    }
    pub fn take_created_session(&mut self) -> Option<SessionInfo> {
        self.created_session.take()
    }
    pub fn is_sessions_expanded(&self, cwd: impl AsRef<Path>) -> bool {
        let cwd = cwd.as_ref();
        self.expanded_sessions.contains(cwd)
    }
    pub fn toggle_sessions(&mut self, cwd: impl AsRef<Path>) {
        let cwd = cwd.as_ref();
        if !self.expanded_sessions.remove(cwd) {
            self.expanded_sessions.insert(cwd.to_owned());
        }
    }
    pub fn collapse_all(&mut self) {
        self.list.collapse_all();
        self.expanded_sessions.clear();
    }

    pub fn render(
        &self,
        owner: &SessionView,
        tab_host: Option<WeakEntity<WorkspaceView>>,
        p: Palette,
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) -> impl IntoElement {
        let host = tab_host.as_ref().and_then(WeakEntity::upgrade);
        let owner_id = cx.entity_id();
        let new_enabled = !owner.management().is_pending()
            && host
                .as_ref()
                .and_then(|host| host.read(cx).active_view())
                .filter(|view| view.entity_id() != owner_id)
                .map_or_else(
                    || owner.can_start_new_chat(),
                    |view| view.read(cx).can_start_new_chat(),
                );
        div()
            .id("sidebar")
            .w_full()
            .h_full()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .bg(p.sidebar().opacity(0.))
            .child(
                div().px_2().py_1().child(
                    Button::new("new-chat")
                        .ghost()
                        .small()
                        .label(text::new_session_prompt())
                        .tooltip(text::choose_project())
                        .icon(Icon::new(IconName::Plus).size(rems(0.9375)))
                        .w_full()
                        .text_color(p.muted())
                        .rounded(cx.theme().radius)
                        .disabled(!new_enabled)
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.uses_sidebar_tab_host() {
                                this.request_new_tab(cx);
                            } else {
                                this.new_chat(window, cx);
                            }
                        })),
                ),
            )
            .child(SessionListView::new(self, owner).render_sessions(p, window, cx))
            .when(!owner.uses_sidebar_tab_host(), |sidebar| {
                let footer = if let Some(host) = host {
                    host.read(cx).sidebar_footer(host.downgrade(), p)
                } else {
                    SidebarFooter::new(p, SettingsButton::new(None, p, false))
                };
                sidebar.child(footer)
            })
    }

    pub fn sync_sidebar_rows(
        &mut self,
        current: Option<&SessionId>,
        cwd: impl Into<PathBuf>,
        title: Option<&str>,
        _cx: &mut Context<SessionView>,
    ) {
        let sessions = self.sidebar_sessions(current, cwd, title);
        self.motion.reconcile(sessions);
    }

    pub fn receive_sidebar_rows(
        &mut self,
        current: Option<&SessionId>,
        cwd: impl Into<PathBuf>,
        title: Option<&str>,
        _cx: &mut Context<SessionView>,
    ) {
        let confirmed: HashSet<_> =
            self.list.entries().iter().map(|session| session.session_id.clone()).collect();
        let sessions = self.sidebar_sessions(current, cwd, title);
        self.motion.receive(sessions, &confirmed);
    }

    fn sidebar_sessions(
        &self,
        current: Option<&SessionId>,
        cwd: impl Into<PathBuf>,
        title: Option<&str>,
    ) -> Vec<SessionInfo> {
        let mut sessions: Vec<_> =
            self.list.projects().flat_map(|cwd| self.list.project_sessions(cwd).cloned()).collect();
        if !self.list.show_archived()
            && let Some(id) = current
            && !self.list.is_archived(id)
            && !sessions.iter().any(|session| &session.session_id == id)
        {
            sessions.insert(0, SessionInfo::new(id.clone(), cwd).title(title.map(str::to_owned)));
        }
        sessions
    }

    pub fn remove_sidebar_sessions(
        &mut self,
        ids: &HashSet<SessionId>,
        current: Option<&SessionId>,
        cwd: impl Into<PathBuf>,
        title: Option<&str>,
        cx: &mut Context<SessionView>,
    ) {
        self.sync_sidebar_rows(current, cwd, title, cx);
        self.motion.delete(ids);
    }
    pub fn locate_current_session(
        &mut self,
        current: Option<&SessionId>,
        directory: impl AsRef<Path>,
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) {
        let directory = directory.as_ref();
        let cwd = current
            .and_then(|id| self.list.session(id))
            .map(|session| session.cwd.as_path())
            .unwrap_or(directory);
        if let Some(id) = current
            && !self.expanded_sessions.contains(cwd)
            && self.motion.projects().get(cwd).is_some_and(|sessions| {
                sessions.iter().skip(SESSION_LIMIT).any(|row| &row.session().session_id == id)
            })
        {
            self.expanded_sessions.insert(cwd.to_owned());
        }
        if !self.list.is_project_expanded(cwd) {
            let cwd = cwd.to_owned();
            self.list.expand_project(cwd);
        }
        let anchor = self.anchor.clone();
        window.on_next_frame(move |window, cx| {
            anchor.scroll_to(window, cx);
            window.on_next_frame(|window, _| window.refresh());
        });
        cx.notify();
    }
}
