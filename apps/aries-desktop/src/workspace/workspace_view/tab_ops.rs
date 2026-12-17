use crate::workspace::workspace_view::*;

impl WorkspaceView {
    pub fn tab_index(&self, id: usize) -> Option<usize> {
        self.tabs.iter().position(|tab| tab.id() == id)
    }

    pub fn active_tab(&self) -> Option<&WorkspaceTab> {
        self.active_id().and_then(|id| self.tab_index(id)).map(|ix| &self.tabs[ix])
    }

    pub fn active_id(&self) -> Option<usize> {
        self.tab_groups.active().selected()
    }

    pub fn push_tab(&mut self, tab: WorkspaceTab) -> usize {
        let index = self.tabs.len();
        self.tab_groups.insert(tab.id(), None);
        self.tabs.push(tab);
        index
    }

    pub fn insert_tab(&mut self, index: usize, tab: WorkspaceTab) {
        let after = index.checked_sub(1).and_then(|ix| self.tabs.get(ix)).map(WorkspaceTab::id);
        self.tab_groups.insert(tab.id(), after);
        self.tabs.insert(index, tab);
    }

    pub fn reconcile_tab_groups(&mut self) {
        self.tab_groups.retain(|id| self.tabs.iter().any(|tab| tab.id() == id));
    }

    pub fn select_tab_id(&mut self, id: usize) {
        if self.tab_groups.select(id).is_some() {
            self.scroll_active_tab();
        }
    }

    pub fn scroll_active_tab(&self) {
        let group = self.tab_groups.active();
        if let Some(id) = group.selected()
            && let Some(ix) = group.tabs().iter().position(|tab| *tab == id)
        {
            group.scroll().scroll_to_item(ix);
        }
    }

    pub fn activate_group(&mut self, group: TabGroupId, cx: &mut Context<Self>) {
        if self.tab_groups.active().id() == group || self.file_confirmation.is_some() {
            return;
        }
        if let Some(id) = self.tab_groups.group(group).and_then(TabGroup::selected) {
            self.select_tab_id(id);
            self.invalidate_file_navigation(cx);
            self.sync_sidebar_active_session(cx);
            cx.notify();
        }
    }

    pub fn has_saving_file(&self, cx: &App) -> bool {
        self.tabs.iter().any(|tab| tab.is_saving(cx))
    }

    pub fn can_navigate(&self, window: &mut Window, cx: &mut App) -> bool {
        self.file_confirmation.is_none()
            && self.pending_file_operations.is_empty()
            && !window.has_active_dialog(cx)
    }

    pub fn begin_navigation(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.can_navigate(window, cx)
            || !self.file_tree.update(cx, |tree, cx| tree.cancel_actions(window, cx))
        {
            return false;
        }
        self.file_navigation_revision = self.file_navigation_revision.wrapping_add(1);
        true
    }

    pub fn activate_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.tabs.get(index).map(WorkspaceTab::id) else {
            return;
        };
        self.select_tab_id(id);
        self.sync_sidebar_active_session(cx);
        self.focus_active_tab(window, cx);
        cx.notify();
    }

    pub fn close_tab(&mut self, id: usize, cx: &mut Context<Self>) {
        if self
            .file_view(id)
            .is_some_and(|view| view.read(cx).is_dirty() || view.read(cx).is_saving())
            || self.pending_file_operations.iter().any(|operation| operation.tab_id() == Some(id))
        {
            return;
        }
        self.remove_tab(id, cx);
    }

    pub fn remove_tab(&mut self, id: usize, cx: &mut Context<Self>) {
        let Some(index) = self.tab_index(id) else {
            return;
        };
        let tab = &self.tabs[index];
        if tab.is_pending(cx) || tab.is_saving(cx) {
            return;
        }
        let active_id = self.active_id();
        let session = tab.session().map(|view| view.entity_id());
        let tab = self.tabs.remove(index);
        let background = match tab {
            WorkspaceTab::Session(tab) if !tab.view().read(cx).is_session_idle() => Some(tab),
            _ => None,
        };
        match background {
            Some(tab) => self.background_tabs.push(tab),
            None => {
                if let Some(session) = session {
                    self.tabs.retain(|tab| {
                        tab.diff_session().is_none_or(|view| view.entity_id() != session)
                    });
                }
            },
        }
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

    pub fn move_tab(
        &mut self,
        drag: &DragTab,
        target: TabGroupId,
        before: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if drag.owner != cx.weak_entity() || !self.can_navigate(window, cx) {
            return;
        }
        let crosses_groups = self.tab_groups.containing(drag.id).is_some_and(|g| g.id() != target);
        if crosses_groups && !self.begin_navigation(window, cx) {
            return;
        }
        if self.tab_groups.move_tab(drag.id, target, before) {
            if let Some(group) = self.tab_groups.group(target)
                && let Some(ix) = group.tabs().iter().position(|id| *id == drag.id)
            {
                group.scroll().scroll_to_item(ix);
            }
            if crosses_groups {
                self.sync_sidebar_active_session(cx);
                self.focus_active_tab(window, cx);
            }
            cx.notify();
        }
    }

    pub fn execute_tab_command(
        &mut self,
        command: TabCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let anchor = match command {
            TabCommand::Close(id) | TabCommand::CloseAll(id) | TabCommand::CloseOthers(id) => id,
        };
        let Some(group) = self.tab_groups.containing(anchor) else {
            return;
        };
        let operations = group
            .tabs()
            .iter()
            .copied()
            .filter(|id| match command {
                TabCommand::Close(_) => *id == anchor,
                TabCommand::CloseAll(_) => true,
                TabCommand::CloseOthers(_) => *id != anchor,
            })
            .filter(|id| self.tab_index(*id).is_some_and(|ix| !self.tabs[ix].is_pending(cx)))
            .map(PendingFileOperation::close)
            .collect();
        self.request_file_operations(operations, window, cx);
    }

    pub fn defer_active_tab_focus(&self, cx: &mut Context<Self>) {
        let id = self.active_id();
        let revision = self.file_navigation_revision;
        let window = self.window;
        let owner = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                let _ = owner.update(cx, |this, cx| {
                    let already_focused =
                        this.active_tab().is_some_and(|tab| tab.contains_focused(window, cx));
                    if this.file_navigation_revision == revision
                        && this.active_id() == id
                        && !window.has_active_dialog(cx)
                        && !already_focused
                    {
                        this.focus_active_tab(window, cx);
                    }
                });
            });
        });
    }

    pub fn focus_active_tab(&self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        self.focus_handle.focus(window, cx);
        if !self.is_sessions_visible() {
            return;
        }
        let id = self.active_id();
        let revision = self.file_navigation_revision;
        let owner = cx.weak_entity();
        window.on_next_frame(move |window, cx| {
            let _ = owner.update(cx, |this, cx| {
                if !this.is_sessions_visible()
                    || this.file_navigation_revision != revision
                    || this.active_id() != id
                    || !this.focus_handle.is_focused(window)
                {
                    return;
                }
                if let Some(tab) = this.active_tab() {
                    tab.focus(window, cx);
                }
            });
        });
    }

    pub fn select_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.tabs.len() || !self.begin_navigation(window, cx) {
            return;
        }
        self.activate_tab(index, window, cx);
    }

    pub fn switch_tab(&mut self, next: bool, window: &mut Window, cx: &mut Context<Self>) {
        let group = self.tab_groups.active();
        let Some(active) =
            group.selected().and_then(|id| group.tabs().iter().position(|tab| *tab == id))
        else {
            return;
        };
        let Some(ix) = adjacent_tab(active, group.tabs().len(), next) else {
            return;
        };
        if let Some(index) = self.tab_index(group.tabs()[ix]) {
            self.select_tab(index, window, cx);
        }
    }
}

fn adjacent_tab(active: usize, count: usize, next: bool) -> Option<usize> {
    if count == 0 {
        return None;
    }
    Some(if next { (active + 1) % count } else { (active + count - 1) % count })
}
