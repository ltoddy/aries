use crate::workspace::workspace_view::*;

impl WorkspaceView {
    pub fn request_quit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.file_confirmation.is_some() || !self.pending_file_operations.is_empty() {
            return;
        }
        self.file_operation_focus = window.focused(cx);
        self.quit_discarded.clear();
        self.pending_file_operations.push_back(PendingFileOperation::quit());
        self.pause_file_operation_auto_save(cx);
        self.advance_file_operations(window, cx);
    }

    pub fn request_file_operations(
        &mut self,
        operations: VecDeque<PendingFileOperation>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.pending_file_operations.is_empty() || !self.can_navigate(window, cx) {
            return;
        }
        self.file_operation_focus = window.focused(cx);
        self.pending_file_operations = operations;
        self.pause_file_operation_auto_save(cx);
        self.advance_file_operations(window, cx);
    }

    pub fn pause_file_operation_auto_save(&self, cx: &mut Context<Self>) {
        let quitting = self
            .pending_file_operations
            .iter()
            .any(|operation| matches!(operation, PendingFileOperation::Quit));
        for tab in &self.tabs {
            if (quitting
                || self
                    .pending_file_operations
                    .iter()
                    .any(|operation| operation.tab_id() == Some(tab.id())))
                && let Some(view) = tab.file()
            {
                view.update(cx, |view, _| view.pause_auto_save());
            }
        }
    }

    pub fn resume_file_auto_save(&self, window: &mut Window, cx: &mut Context<Self>) {
        for view in self.tabs.iter().filter_map(WorkspaceTab::file) {
            view.update(cx, |view, cx| view.resume_auto_save(window, cx));
        }
    }

    pub fn advance_file_operations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .file_confirmation
            .as_ref()
            .is_some_and(|confirmation| confirmation.dialog_id.is_some())
        {
            return;
        }
        while let Some(operation) = self.pending_file_operations.front().copied() {
            if matches!(operation, PendingFileOperation::Quit)
                && self.tabs.iter().all(|tab| {
                    self.quit_discarded.contains(&tab.id())
                        || tab.file().is_none_or(|view| {
                            !view.read(cx).is_dirty() && !view.read(cx).is_saving()
                        })
                })
            {
                self.pending_file_operations.clear();
                self.file_operation_wait = None;
                cx.quit();
                return;
            }
            if window.has_active_dialog(cx)
                || !self.file_tree.update(cx, |tree, cx| tree.cancel_actions(window, cx))
            {
                self.wait_for_file_operations(window, cx);
                return;
            }
            self.file_operation_wait = None;
            if let Some(id) = operation.tab_id() {
                if let Some(view) = self.file_view(id).cloned() {
                    view.update(cx, |view, _| view.pause_auto_save());
                    if view.read(cx).is_saving() {
                        self.wait_for_file_operations(window, cx);
                        return;
                    }
                    let reload = matches!(operation, PendingFileOperation::Reload(_));
                    let dirty = view.read(cx).is_dirty();
                    let confirmed = self.file_confirmation.as_ref().is_some_and(|confirmation| {
                        confirmation.operation == operation
                            && (!confirmation.saving_requested || !dirty)
                    });
                    if !confirmed && (reload || dirty) {
                        if !reload && view.read(cx).save_error().is_none() {
                            view.update(cx, |view, cx| view.save(window, cx));
                            self.wait_for_file_operations(window, cx);
                            return;
                        }
                        self.invalidate_file_navigation(cx);
                        let owner = cx.weak_entity();
                        let dialog_id = window.open_dialog(cx, move |dialog, _, cx| {
                            let Some(entity) = owner.upgrade() else {
                                return dialog.on_ok(|_, _, _| false);
                            };
                            entity.read(cx).render_file_confirmation(
                                dialog,
                                operation,
                                owner.clone(),
                                cx,
                            )
                        });
                        self.file_confirmation = Some(FileConfirmation::new(operation, dialog_id));
                        cx.notify();
                        return;
                    }
                }
                self.file_confirmation = None;
                self.pending_file_operations.pop_front();
                self.apply_file_operation(operation, window, cx);
            } else {
                let dirty = self.tabs.iter().find(|tab| {
                    !self.quit_discarded.contains(&tab.id())
                        && tab.file().is_some_and(|view| {
                            view.read(cx).is_dirty() || view.read(cx).is_saving()
                        })
                });
                if let Some(tab) = dirty {
                    self.pending_file_operations
                        .push_front(PendingFileOperation::quit_file(tab.id()));
                }
            }
        }
        self.file_operation_focus = None;
        self.quit_discarded.clear();
        self.file_operation_wait = None;
        self.resume_file_auto_save(window, cx);
        if !self.active_tab().is_some_and(|tab| tab.contains_focused(window, cx)) {
            self.focus_active_tab(window, cx);
        }
        cx.notify();
    }

    pub fn wait_for_file_operations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.file_operation_wait.is_some() {
            return;
        }
        self.file_operation_wait = Some(cx.spawn_in(window, async move |owner, cx| {
            cx.background_executor().timer(Duration::from_millis(100)).await;
            let _ = owner.update_in(cx, |this, window, cx| {
                this.file_operation_wait = None;
                this.advance_file_operations(window, cx);
            });
        }));
    }

    pub fn apply_file_operation(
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

    fn idle_confirmation_tab(&self, dialog_id: DialogId, cx: &App) -> Option<usize> {
        let confirmation = self.file_confirmation.as_ref()?;
        let id = confirmation.operation.tab_id()?;
        (self.pending_file_operations.front() == Some(&confirmation.operation)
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
        if matches!(self.pending_file_operations.front(), Some(PendingFileOperation::Reload(_)))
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
        if let Some(confirmation) = &mut self.file_confirmation {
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
        if matches!(self.pending_file_operations.front(), Some(PendingFileOperation::QuitFile(_))) {
            self.quit_discarded.insert(id);
        }
        self.finish_file_confirmation(dialog_id, window, cx);
    }

    pub fn finish_file_confirmation(
        &mut self,
        dialog_id: DialogId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(confirmation) = &mut self.file_confirmation else { return };
        if confirmation.dialog_id != Some(dialog_id)
            || self.pending_file_operations.front() != Some(&confirmation.operation)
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
        self.file_confirmation = None;
        window.close_dialog_by_id(dialog_id, cx);
        self.pending_file_operations.clear();
        self.quit_discarded.clear();
        self.file_operation_wait = None;
        cx.defer_in(window, |this, window, cx| {
            if this.pending_file_operations.is_empty() {
                this.resume_file_auto_save(window, cx);
            }
        });
        if let Some(focus) = self.file_operation_focus.take() {
            window.defer(cx, move |window, cx| {
                if !window.has_active_dialog(cx) {
                    focus.focus(window, cx);
                }
            });
        }
        cx.notify();
    }

    pub fn render_file_confirmation(
        &self,
        dialog: Dialog,
        operation: PendingFileOperation,
        owner: WeakEntity<Self>,
        cx: &App,
    ) -> Dialog {
        let dialog_id = self
            .file_confirmation
            .as_ref()
            .filter(|c| c.operation == operation)
            .and_then(|c| c.dialog_id);
        let (Some(id), Some(tab_id)) = (dialog_id, operation.tab_id()) else {
            return dialog.on_ok(|_, _, _| false).on_cancel(|_, _, _| false);
        };
        let busy = self.idle_confirmation_tab(id, cx).is_none();
        let view = self.file_view(tab_id).map(|view| view.read(cx));
        let target = view.and_then(FileView::target);
        let name = target.map(|target| {
            target.path().file_name().unwrap_or(target.path().as_os_str()).to_string_lossy()
        });
        let reload = matches!(operation, PendingFileOperation::Reload(_));
        let title = if reload {
            text::confirm_reload(name.unwrap_or_default())
        } else if busy {
            text::saving_file(name.unwrap_or_default())
        } else {
            text::autosave_failed_file(name.unwrap_or_default())
        };
        let save = owner.clone();
        let cancel = owner.clone();
        let discard = owner.clone();
        let enter = owner.clone();
        let confirm = owner.clone();
        let dirty = view.is_some_and(FileView::is_dirty);
        let retry = busy || view.is_some_and(|view| view.is_dirty() && view.save_error().is_some());
        let disabled_save = busy
            || view.is_none_or(|view| {
                if reload && !retry { !view.is_open() } else { !view.is_ready() || !dirty }
            });
        dialog
            .title(title)
            .w(cx.theme().font_size * 28.)
            .entrance(DialogEntrance::None)
            .overlay_closable(false)
            .close_button(false)
            .on_ok(move |_, window, cx| {
                let _ = save.update(cx, |this, cx| this.save_file_confirmation(id, window, cx));
                false
            })
            .on_cancel(move |_, window, cx| {
                let _ = cancel.update(cx, |this, cx| this.cancel_file_confirmation(id, window, cx));
                false
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .min_w_0()
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .whitespace_normal()
                            .child(
                                target
                                    .map(|target| target.path().display().to_string())
                                    .unwrap_or_default(),
                            ),
                    )
                    .child(if reload {
                        text::reload_warning()
                    } else if busy {
                        text::retrying_save()
                    } else {
                        text::autosave_recovery()
                    })
                    .when(busy, |body| {
                        body.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .child(Spinner::new().small())
                                .child(text::saving()),
                        )
                    })
                    .when_some(view.and_then(FileView::save_error), |body, error| {
                        body.child(
                            div().text_sm().text_color(cx.theme().danger).child(error.to_owned()),
                        )
                    }),
            )
            .footer(
                div()
                    .capture_key_down(move |event, window, cx| {
                        if event.keystroke.key == "enter"
                            && event.keystroke.modifiers == Modifiers::default()
                        {
                            window.prevent_default();
                            cx.stop_propagation();
                            let _ = enter
                                .update(cx, |this, cx| this.save_file_confirmation(id, window, cx));
                        }
                    })
                    .capture_action(move |_: &Confirm, window, cx| {
                        cx.stop_propagation();
                        let _ = confirm
                            .update(cx, |this, cx| this.save_file_confirmation(id, window, cx));
                    })
                    .child(
                        DialogFooter::new()
                            .when(dirty && (!reload || retry), |footer| {
                                footer.child(
                                    Button::new(("discard-file-changes", tab_id))
                                        .danger()
                                        .label(text::discard_changes())
                                        .disabled(busy)
                                        .on_click(move |_, window, cx| {
                                            let _ = discard.update(cx, |this, cx| {
                                                this.discard_file_confirmation(id, window, cx);
                                            });
                                        }),
                                )
                            })
                            .child(div().flex_shrink_0().child(DialogClose::new().trigger(
                                |button| {
                                    button
                                        .label(text::cancel())
                                        .accessibility_label(text::cancel())
                                        .disabled(busy)
                                },
                            )))
                            .when(retry || reload, |footer| {
                                footer.child(
                                    Button::new(("save-file-changes", tab_id))
                                        .primary()
                                        .when(reload && !retry && dirty, |button| button.danger())
                                        .label(if retry {
                                            text::retry_save()
                                        } else if dirty {
                                            text::discard_changes()
                                        } else {
                                            text::reload()
                                        })
                                        .disabled(disabled_save)
                                        .on_click(move |_, window, cx| {
                                            let _ = owner.update(cx, |this, cx| {
                                                this.save_file_confirmation(id, window, cx)
                                            });
                                        }),
                                )
                            }),
                    ),
            )
    }
}
