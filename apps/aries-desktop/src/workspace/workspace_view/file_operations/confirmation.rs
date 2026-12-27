use gpui_kit::base::actions::Confirm;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::{Dialog, DialogClose, DialogEntrance, DialogFooter};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::files::FileView;
use crate::workspace::workspace_view::WorkspaceView;
use crate::workspace::workspace_view::file_operations::PendingFileOperation;

impl WorkspaceView {
    pub fn render_file_confirmation(
        &self,
        dialog: Dialog,
        operation: PendingFileOperation,
        owner: WeakEntity<Self>,
        cx: &App,
    ) -> Dialog {
        let dialog_id = self.file_operations.confirmation_dialog_id(operation);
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
