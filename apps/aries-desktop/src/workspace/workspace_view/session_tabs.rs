use crate::pet::{PetActivity, PetSession};
use crate::workspace::workspace_view::*;

fn matching_git_source<'a, T>(
    directory: &Path,
    mut sources: impl Iterator<Item = (T, &'a Path)>,
) -> Option<T> {
    sources.find_map(|(source, configured)| (configured == directory).then_some(source))
}

impl WorkspaceView {
    pub fn selected_session_view(&self) -> Option<&Entity<SessionView>> {
        let tab = self.active_tab()?;
        tab.session().or_else(|| tab.diff_session())
    }

    pub fn selected_file_view(&self) -> Option<&Entity<FileView>> {
        self.active_tab().and_then(WorkspaceTab::file)
    }

    pub fn active_view(&self) -> Option<&Entity<SessionView>> {
        self.is_sessions_visible().then(|| self.selected_session_view()).flatten()
    }

    pub fn active_file_view(&self) -> Option<&Entity<FileView>> {
        self.is_sessions_visible().then(|| self.selected_file_view()).flatten()
    }

    pub fn git_source(&self, cx: &App) -> Option<&Entity<SessionView>> {
        self.active_view().or_else(|| {
            let directory = self.selected_file_directory(cx)?;
            let sources = self
                .tabs
                .iter()
                .filter_map(WorkspaceTab::session)
                .chain(std::iter::once(&self.sidebar))
                .map(|view| (view, view.read(cx).git_panel().directory()));
            matching_git_source(&directory, sources)
        })
    }

    pub fn current_directory(&self, cx: &App) -> PathBuf {
        self.selected_file_directory(cx).unwrap_or_else(|| self.cwd.clone())
    }

    pub fn session_views(&self) -> impl Iterator<Item = &Entity<SessionView>> {
        self.tabs
            .iter()
            .filter_map(WorkspaceTab::session)
            .chain(self.archived_tabs.iter().map(Tab::view))
            .chain(self.background_tabs.iter().map(Tab::view))
    }

    pub fn sync_sidebar_session_states(&self, cx: &mut Context<Self>) {
        let states = self
            .tabs
            .iter()
            .filter_map(WorkspaceTab::session)
            .chain(self.background_tabs.iter().map(Tab::view))
            .flat_map(|view| view.read(cx).session_states())
            .map(|(id, state)| (id.clone(), state))
            .collect();
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.with_sidebar(|sidebar| sidebar.sync_session_states(states, cx));
        });
    }

    pub fn pet_sessions(&self, cx: &App) -> Vec<PetSession> {
        std::iter::once(&self.sidebar)
            .chain(self.tabs.iter().filter_map(WorkspaceTab::session))
            .chain(self.background_tabs.iter().map(Tab::view))
            .map(|view| {
                let execution = view.read(cx).execution();
                let conversation = execution.conversation();
                let activity = if execution.permission().is_some() {
                    PetActivity::waiting()
                } else if conversation.is_busy() {
                    PetActivity::working()
                } else if conversation.error().is_some() {
                    PetActivity::failed()
                } else {
                    PetActivity::idle()
                };
                PetSession::new(
                    view.entity_id(),
                    activity,
                    execution.pet_completion(),
                    execution.pet_usage(),
                )
            })
            .collect()
    }

    pub fn focus_pet_session(&mut self, id: EntityId, window: &mut Window, cx: &mut Context<Self>) {
        if self.sidebar.entity_id() == id {
            if self.can_navigate(window, cx) {
                self.select_sidebar_pane(Pane::sessions(), window, cx);
            }
            return;
        }
        if let Some(index) = self
            .tabs
            .iter()
            .position(|tab| tab.session().is_some_and(|view| view.entity_id() == id))
        {
            self.select_tab(index, window, cx);
            return;
        }
        if let Some(index) =
            self.background_tabs.iter().position(|tab| tab.view().entity_id() == id)
        {
            self.restore_background_tab(index, window, cx);
        }
    }

    pub fn new_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(view) = self.selected_session_view() {
            view.update(cx, |view, cx| view.new_chat_in_current_directory(window, cx));
        } else {
            let directory =
                self.selected_file_directory(cx).unwrap_or_else(|| self.home_dir.clone());
            self.sidebar.update(cx, |view, cx| view.new_chat_in_directory(directory, window, cx));
        }
    }

    pub fn new_tab_in_directory(
        &mut self,
        directory: impl Into<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.create_tab(directory.into(), window, cx);
    }

    pub fn create_tab(&mut self, directory: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        if !self.pending_file_operations.is_empty() {
            return;
        }
        if !self.file_tree.update(cx, |tree, cx| tree.cancel_actions(window, cx)) {
            return;
        }
        self.file_navigation_revision = self.file_navigation_revision.wrapping_add(1);
        let id = self.next_id;
        self.next_id += 1;
        let view = Self::create_chat_view(
            &directory,
            &self.agent,
            &self.backups_dir,
            SessionRenderMode::Main,
            window,
            cx,
        );
        let subscription = Self::observe_tab(&view, window, cx);
        let index = self.push_tab(WorkspaceTab::new_session(id, view.clone(), subscription));
        self.file_tree.update(cx, |tree, cx| tree.set_directory(directory.clone(), cx));
        self.activate_tab(index, window, cx);
        let view = view.downgrade();
        cx.spawn_in(window, async move |_, cx| {
            let _ = cx.update(|window, cx| {
                let _ = view.update(cx, |view, cx| view.start_new_chat(directory, window, cx));
            });
        })
        .detach();
        cx.notify();
    }

    pub fn open_session(
        &mut self,
        session: SessionInfo,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if session.archived.unwrap_or(false)
            || self.sidebar.read(cx).management().is_pending()
            || !self.pending_file_operations.is_empty()
        {
            return;
        }
        if !self.file_tree.update(cx, |tree, cx| tree.cancel_actions(window, cx)) {
            return;
        }
        self.file_navigation_revision = self.file_navigation_revision.wrapping_add(1);
        let session_id = session.session_id.clone();
        if let Some(index) = self
            .background_tabs
            .iter()
            .position(|tab| tab.view().read(cx).matches_session(&session_id))
        {
            self.restore_background_tab(index, window, cx);
            self.set_sidebar_session(session_id, cx);
            return;
        }
        if let Some(index) = self
            .archived_tabs
            .iter()
            .position(|tab| tab.view().read(cx).matches_session(&session_id))
        {
            let tab = self.archived_tabs.remove(index);
            tab.view().update(cx, |view, cx| view.reload_archived_session(session, window, cx));
            let index = self.push_tab(WorkspaceTab::resumed_session(tab));
            self.select_tab(index, window, cx);
            return;
        }
        if let Some(index) = self.find_session_tab(&session_id, cx) {
            self.select_tab(index, window, cx);
            self.set_sidebar_session(session_id, cx);
            cx.notify();
            return;
        }
        if let Some(view) = self.active_view()
            && view.read(cx).is_empty_tab(cx)
        {
            view.update(cx, |view, cx| view.queue_session_load(session, cx));
            self.focus_active_tab(window, cx);
            self.set_sidebar_session(session_id, cx);
            cx.notify();
            return;
        }
        let id = self.next_id;
        self.next_id += 1;
        let view = Self::create_chat_view(
            &session.cwd,
            &self.agent,
            &self.backups_dir,
            SessionRenderMode::Main,
            window,
            cx,
        );
        let subscription = Self::observe_tab(&view, window, cx);
        view.update(cx, |view, cx| view.queue_session_load(session, cx));
        self.push_tab(WorkspaceTab::new_session(id, view, subscription));
        self.select_tab_id(id);
        self.set_sidebar_session(session_id, cx);
        self.focus_active_tab(window, cx);
        cx.notify();
    }

    pub fn restore_background_tab(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if index >= self.background_tabs.len() {
            return;
        }
        let tab = self.background_tabs.remove(index);
        let index = self.push_tab(WorkspaceTab::resumed_session(tab));
        self.select_tab(index, window, cx);
    }

    pub fn find_session_tab(&self, id: &SessionId, cx: &App) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.session().is_some_and(|view| view.read(cx).matches_session(id)))
    }

    pub fn session_management_source(
        &self,
        id: &SessionId,
        cx: &App,
    ) -> Option<&Entity<SessionView>> {
        self.session_views().find(|view| view.read(cx).matches_session(id))
    }

    pub fn forward_session_management_event(
        &mut self,
        event: Event,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let sidebar = self.sidebar.clone();
        window.defer(cx, move |window, cx| {
            sidebar.update(cx, |sidebar, cx| sidebar.apply_event(event, window, cx));
        });
    }

    pub fn fail_session_management(&mut self, id: &SessionId, cx: &mut Context<Self>) {
        let sidebar = self.sidebar.clone();
        let id = id.clone();
        cx.defer(move |cx| {
            sidebar.update(cx, |sidebar, cx| sidebar.fail_session_management(&id, cx));
        });
    }

    pub fn session_management_available(&self, id: &SessionId, cx: &App) -> bool {
        self.session_views().filter(|view| view.read(cx).matches_session(id)).all(|view| {
            let view = view.read(cx);
            view.is_session_idle() && !view.execution().is_disconnected()
        })
    }
    pub fn lock_session_management(
        &mut self,
        id: &SessionId,
        locked: bool,
        cx: &mut Context<Self>,
    ) {
        for view in self.session_views() {
            if view.read(cx).matches_session(id) {
                view.update(cx, |view, cx| view.set_management_lock(locked, cx));
            }
        }
    }
    pub fn sync_session_title(&mut self, id: &SessionId, title: String, cx: &mut Context<Self>) {
        for view in self.session_views() {
            view.update(cx, |view, cx| view.sync_session_title(id, title.clone(), cx));
        }
        self.sync_sidebar_active_session(cx);
        cx.notify();
    }
    pub fn close_archived_session(&mut self, id: &SessionId, cx: &mut Context<Self>) {
        let active_id = self.active_id();
        let mut index = 0;
        while index < self.tabs.len() {
            if self.tabs[index].session().is_some_and(|view| view.read(cx).matches_session(id)) {
                let tab = self.tabs.remove(index);
                if let WorkspaceTab::Session(tab) = tab {
                    self.archived_tabs.push(tab);
                }
            } else {
                index += 1;
            }
        }
        self.tabs
            .retain(|tab| tab.diff_session().is_none_or(|view| !view.read(cx).matches_session(id)));
        self.reconcile_tab_groups();
        let changed_active = active_id != self.active_id();
        if changed_active {
            self.invalidate_file_navigation(cx);
            self.scroll_active_tab();
        }
        self.sync_sidebar_active_session(cx);
        if changed_active {
            self.defer_active_tab_focus(cx);
        }
        cx.notify();
    }
    pub fn close_deleted_sessions(&mut self, deleted: &HashSet<SessionId>, cx: &mut Context<Self>) {
        self.archived_tabs
            .retain(|tab| !deleted.iter().any(|id| tab.view().read(cx).matches_session(id)));
        self.background_tabs
            .retain(|tab| !deleted.iter().any(|id| tab.view().read(cx).matches_session(id)));
        let ids: Vec<_> = self
            .tabs
            .iter()
            .filter(|tab| {
                tab.session()
                    .is_some_and(|view| deleted.iter().any(|id| view.read(cx).matches_session(id)))
            })
            .map(WorkspaceTab::id)
            .collect();
        for id in ids {
            self.close_tab(id, cx);
        }
        self.sync_sidebar_session_states(cx);
    }
}
