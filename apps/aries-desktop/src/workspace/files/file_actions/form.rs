use gpui_kit::base::actions::Confirm;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::dialog::{Dialog, DialogFooter};
use gpui_kit::component::input::Input;
use gpui_kit::component::{ActiveTheme, Disableable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::tools as text;
use crate::workspace::files::file_actions::{FileActions, validate_basename};

impl FileActions {
    pub fn render_dialog(
        &self,
        dialog: Dialog,
        owner: WeakEntity<Self>,
        revision: u64,
        cx: &App,
    ) -> Dialog {
        let Some(form) = self.form.as_ref().filter(|form| form.revision == revision) else {
            return dialog.close_button(false).on_ok(|_, _, _| false).on_cancel(|_, _, _| false);
        };
        let busy = self.is_busy();
        let valid = form
            .input
            .as_ref()
            .is_none_or(|input| validate_basename(input.read(cx).value().as_str()).is_ok());
        let cancel = owner.clone();
        let dialog_id = form.dialog_id;
        let dismiss = move |window: &mut Window, cx: &mut App| {
            cx.stop_propagation();
            if cancel.update(cx, |this, cx| this.dismiss_form(revision, window, cx)).is_err() {
                window.close_dialog_by_id(dialog_id, cx);
            }
        };
        let action_cancel = dismiss.clone();
        let button_cancel = dismiss.clone();
        let confirm = move |window: &mut Window, cx: &mut App| {
            let _ = owner.update(cx, |this, cx| this.confirm(revision, window, cx));
        };
        let button_confirm = confirm.clone();
        let content = div()
            .flex()
            .flex_col()
            .gap_2()
            .min_w_0()
            .child(
                div()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .whitespace_normal()
                    .child(form.command.path().display().to_string()),
            )
            .when(form.command.is_delete(), |content| {
                let consequence = if form
                    .prepared
                    .as_ref()
                    .and_then(|prepared| prepared.entry_metadata())
                    .is_some_and(|metadata| metadata.file_type().is_symlink())
                {
                    text::deleting_link()
                } else {
                    text::deleting_entry()
                };
                content.child(consequence)
            })
            .when_some(form.input.as_ref(), |content, input| {
                content
                    .child(text::name())
                    .child(Input::new(input).aria_label(text::name()).disabled(busy))
            })
            .when(busy, |content| {
                content.child(if self.submitted {
                    text::operation_busy()
                } else {
                    text::validating_path()
                })
            })
            .when_some(self.error.clone(), |content, error| {
                content.child(div().text_sm().text_color(cx.theme().danger).child(error))
            });
        dialog
            .title(form.command.title())
            .w(cx.theme().font_size * 28.)
            .overlay_closable(false)
            .close_button(!self.submitted)
            .on_ok(move |_, window, cx| {
                confirm(window, cx);
                false
            })
            .on_cancel(move |_, window, cx| {
                dismiss(window, cx);
                false
            })
            .child(content)
            .footer(
                DialogFooter::new()
                    .child(
                        Button::new(("cancel-file-action", revision))
                            .label(text::cancel())
                            .disabled(self.submitted)
                            .on_action(move |_: &Confirm, window, cx| action_cancel(window, cx))
                            .on_click(move |_, window, cx| button_cancel(window, cx)),
                    )
                    .child(
                        Button::new(("confirm-file-action", revision))
                            .primary()
                            .when(form.command.is_delete(), |button| button.danger())
                            .label(form.command.label())
                            .disabled(busy || form.prepared.is_none() || !valid)
                            .on_click(move |_, window, cx| button_confirm(window, cx)),
                    ),
            )
    }
}
