use std::collections::{HashSet, VecDeque};
use std::time::Duration;

use gpui_kit::component::WindowExt;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::{App, Context, FocusHandle, Task, Window};

use crate::workspace::workspace_view::{WorkspaceTab, WorkspaceView};

mod confirmation;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PendingFileOperation {
    Close(usize),
    Reload(usize),
    QuitFile(usize),
    Quit,
}

impl PendingFileOperation {
    pub fn close(id: usize) -> Self {
        Self::Close(id)
    }

    pub fn reload(id: usize) -> Self {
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

struct FileConfirmation {
    operation: PendingFileOperation,
    dialog_id: Option<DialogId>,
    saving_requested: bool,
}

impl FileConfirmation {
    fn new(operation: PendingFileOperation, dialog_id: DialogId) -> Self {
        Self { operation, dialog_id: Some(dialog_id), saving_requested: false }
    }
}

#[derive(Default)]
pub struct FileOperations {
    pending: VecDeque<PendingFileOperation>,
    confirmation: Option<FileConfirmation>,
    previous_focus: Option<FocusHandle>,
    quit_discarded: HashSet<usize>,
    wait: Option<Task<()>>,
}

impl FileOperations {
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn has_confirmation(&self) -> bool {
        self.confirmation.is_some()
    }

    pub fn has_pending_for_tab(&self, id: usize) -> bool {
        self.pending.iter().any(|operation| operation.tab_id() == Some(id))
    }

    pub fn is_busy(&self) -> bool {
        self.has_confirmation() || self.has_pending()
    }

    fn has_open_confirmation(&self) -> bool {
        self.confirmation.as_ref().is_some_and(|confirmation| confirmation.dialog_id.is_some())
    }

    fn confirmation_dialog_id(&self, operation: PendingFileOperation) -> Option<DialogId> {
        self.confirmation
            .as_ref()
            .filter(|confirmation| confirmation.operation == operation)
            .and_then(|confirmation| confirmation.dialog_id)
    }
}

impl WorkspaceView {
    pub fn request_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.file_operations.is_busy() {
            return;
        }
        self.file_operations.previous_focus = window.focused(cx);
        self.file_operations.quit_discarded.clear();
        self.file_operations.pending.push_back(PendingFileOperation::quit());
        self.pause_file_operation_auto_save(cx);
        self.advance_file_operations(window, cx);
    }

    pub fn request_file_operations(
        &mut self,
        operations: VecDeque<PendingFileOperation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_navigate(window, cx) {
            return;
        }
        self.file_operations.previous_focus = window.focused(cx);
        self.file_operations.pending = operations;
        self.pause_file_operation_auto_save(cx);
        self.advance_file_operations(window, cx);
    }

    fn pause_file_operation_auto_save(&self, cx: &mut Context<Self>) {
        let quitting = self.file_operations.pending.contains(&PendingFileOperation::quit());
        for tab in &self.tabs {
            if (quitting || self.file_operations.has_pending_for_tab(tab.id()))
                && let Some(view) = tab.file()
            {
                view.update(cx, |view, _| view.pause_auto_save());
            }
        }
    }

    fn resume_file_auto_save(&self, window: &mut Window, cx: &mut Context<Self>) {
        for view in self.tabs.iter().filter_map(WorkspaceTab::file) {
            view.update(cx, |view, cx| view.resume_auto_save(window, cx));
        }
    }

    fn advance_file_operations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.file_operations.has_open_confirmation() {
            return;
        }
        while let Some(operation) = self.file_operations.pending.front().copied() {
            if matches!(operation, PendingFileOperation::Quit) && self.next_quit_file(cx).is_none()
            {
                self.file_operations.pending.clear();
                self.file_operations.wait = None;
                cx.quit();
                return;
            }
            if window.has_active_dialog(cx)
                || !self.file_tree.update(cx, |tree, cx| tree.cancel_actions(window, cx))
            {
                self.wait_for_file_operations(window, cx);
                return;
            }
            self.file_operations.wait = None;
            let Some(id) = operation.tab_id() else {
                if let Some(id) = self.next_quit_file(cx) {
                    self.file_operations.pending.push_front(PendingFileOperation::quit_file(id));
                }
                continue;
            };
            if !self.prepare_file_operation(operation, id, window, cx) {
                return;
            }
            self.file_operations.confirmation = None;
            self.file_operations.pending.pop_front();
            self.apply_file_operation(operation, window, cx);
        }
        self.file_operations.previous_focus = None;
        self.file_operations.quit_discarded.clear();
        self.file_operations.wait = None;
        self.resume_file_auto_save(window, cx);
        if !self.active_tab().is_some_and(|tab| tab.contains_focused(window, cx)) {
            self.focus_active_tab(window, cx);
        }
        cx.notify();
    }

    fn next_quit_file(&self, cx: &App) -> Option<usize> {
        self.tabs
            .iter()
            .find(|tab| {
                !self.file_operations.quit_discarded.contains(&tab.id())
                    && tab
                        .file()
                        .is_some_and(|view| view.read(cx).is_dirty() || view.read(cx).is_saving())
            })
            .map(WorkspaceTab::id)
    }

    fn prepare_file_operation(
        &mut self,
        operation: PendingFileOperation,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(view) = self.file_view(id).cloned() else {
            return true;
        };
        view.update(cx, |view, _| view.pause_auto_save());
        if view.read(cx).is_saving() {
            self.wait_for_file_operations(window, cx);
            return false;
        }
        let reload = matches!(operation, PendingFileOperation::Reload(_));
        let dirty = view.read(cx).is_dirty();
        let confirmed = self.file_operations.confirmation.as_ref().is_some_and(|confirmation| {
            confirmation.operation == operation && (!confirmation.saving_requested || !dirty)
        });
        if confirmed || (!reload && !dirty) {
            return true;
        }
        if !reload && view.read(cx).save_error().is_none() {
            view.update(cx, |view, cx| view.save(window, cx));
            self.wait_for_file_operations(window, cx);
            return false;
        }
        self.open_file_confirmation(operation, window, cx);
        false
    }

    fn open_file_confirmation(
        &mut self,
        operation: PendingFileOperation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.invalidate_file_navigation(cx);
        let owner = cx.weak_entity();
        let dialog_id = window.open_dialog(cx, move |dialog, _, cx| {
            let Some(entity) = owner.upgrade() else {
                return dialog.on_ok(|_, _, _| false);
            };
            entity.read(cx).render_file_confirmation(dialog, operation, owner.clone(), cx)
        });
        self.file_operations.confirmation = Some(FileConfirmation::new(operation, dialog_id));
        cx.notify();
    }

    fn wait_for_file_operations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.file_operations.wait.is_some() {
            return;
        }
        self.file_operations.wait = Some(cx.spawn_in(window, async move |owner, cx| {
            cx.background_executor().timer(Duration::from_millis(100)).await;
            let _ = owner.update_in(cx, |this, window, cx| {
                this.file_operations.wait = None;
                this.advance_file_operations(window, cx);
            });
        }));
    }

    fn apply_file_operation(
        &mut self,
        operation: PendingFileOperation,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match operation {
            PendingFileOperation::Close(id) => self.remove_tab(id, cx),
            PendingFileOperation::Reload(id) => {
                if let Some(view) = self.file_view(id) {
                    view.update(cx, |view, cx| {
                        view.reload_discarding(window, cx);
                        view.resume_auto_save(window, cx);
                    });
                }
                self.resolve_file_identity(id, window, cx);
            },
            PendingFileOperation::QuitFile(_) => {},
            PendingFileOperation::Quit => {},
        }
    }

    pub fn update_file_operations_after_file_change(
        &mut self,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(confirmation) = &self.file_operations.confirmation
            && confirmation.operation.tab_id() == Some(id)
            && self.file_operations.pending.front() == Some(&confirmation.operation)
            && confirmation.saving_requested
            && let Some(dialog_id) = confirmation.dialog_id
            && let Some(view) = self.file_view(id).cloned()
            && !view.read(cx).is_saving()
        {
            if view.read(cx).save_error().is_none() {
                if view.read(cx).is_dirty() {
                    view.update(cx, |view, cx| view.save(window, cx));
                } else {
                    self.finish_file_confirmation(dialog_id, window, cx);
                    return;
                }
            } else if let Some(confirmation) = &mut self.file_operations.confirmation {
                confirmation.saving_requested = false;
                window.refresh();
                cx.notify();
            }
        }
        if !self.file_operations.has_confirmation() && self.file_operations.has_pending() {
            self.advance_file_operations(window, cx);
        }
    }

    fn idle_confirmation_tab(&self, dialog_id: DialogId, cx: &App) -> Option<usize> {
        let confirmation = self.file_operations.confirmation.as_ref()?;
        let id = confirmation.operation.tab_id()?;
        (self.file_operations.pending.front() == Some(&confirmation.operation)
            && confirmation.dialog_id == Some(dialog_id)
            && !confirmation.saving_requested
            && self.file_view(id).is_none_or(|view| !view.read(cx).is_saving()))
        .then_some(id)
    }

    fn save_file_confirmation(
        &mut self,
        dialog_id: DialogId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.idle_confirmation_tab(dialog_id, cx) else {
            return;
        };
        let Some(view) = self.file_view(id).cloned() else {
            return;
        };
        if matches!(self.file_operations.pending.front(), Some(PendingFileOperation::Reload(_)))
            && (!view.read(cx).is_dirty() || view.read(cx).save_error().is_none())
        {
            self.discard_file_confirmation(dialog_id, window, cx);
            return;
        }
        if !view.read(cx).is_ready()
            || !view.read(cx).is_dirty()
            || view.read(cx).save_error().is_none()
        {
            return;
        }
        view.update(cx, |view, cx| {
            view.pause_auto_save();
            view.save(window, cx);
        });
        if let Some(confirmation) = &mut self.file_operations.confirmation {
            confirmation.saving_requested = view.read(cx).is_saving();
        }
        window.refresh();
        cx.notify();
    }

    fn discard_file_confirmation(
        &mut self,
        dialog_id: DialogId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(id) = self.idle_confirmation_tab(dialog_id, cx) else {
            return;
        };
        if matches!(self.file_operations.pending.front(), Some(PendingFileOperation::QuitFile(_))) {
            self.file_operations.quit_discarded.insert(id);
        }
        self.finish_file_confirmation(dialog_id, window, cx);
    }

    fn finish_file_confirmation(
        &mut self,
        dialog_id: DialogId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(confirmation) = &mut self.file_operations.confirmation else { return };
        if confirmation.dialog_id != Some(dialog_id)
            || self.file_operations.pending.front() != Some(&confirmation.operation)
        {
            return;
        }
        confirmation.dialog_id = None;
        window.close_dialog_by_id(dialog_id, cx);
        cx.defer_in(window, Self::advance_file_operations);
        cx.notify();
    }

    fn cancel_file_confirmation(
        &mut self,
        dialog_id: DialogId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.idle_confirmation_tab(dialog_id, cx).is_none() {
            return;
        }
        self.file_operations.confirmation = None;
        window.close_dialog_by_id(dialog_id, cx);
        self.file_operations.pending.clear();
        self.file_operations.quit_discarded.clear();
        self.file_operations.wait = None;
        cx.defer_in(window, |this, window, cx| {
            if !this.file_operations.has_pending() {
                this.resume_file_auto_save(window, cx);
            }
        });
        if let Some(focus) = self.file_operations.previous_focus.take() {
            window.defer(cx, move |window, cx| {
                if !window.has_active_dialog(cx) {
                    focus.focus(window, cx);
                }
            });
        }
        cx.notify();
    }
}
