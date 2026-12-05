use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Enter, Escape, IndentInline, MoveDown, MoveUp};
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::workspace::conversation::{
    CommandMenuAction, ComposerButtons, ComposerInput, ComposerLayout, PermissionPrompt, SendMode,
};
use crate::workspace::session::session_view::SessionView;
use crate::workspace::settings::palette::Palette;
use crate::workspace::settings::{ChatWidth, SendKey};

#[cfg(target_os = "macos")]
mod dictation;

impl SessionView {
    pub fn render_composer(
        &self,
        width: ChatWidth,
        p: Palette,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let conversation = self.execution.conversation();
        let busy = conversation.is_busy();
        let stopping = self.execution.is_stopping();
        let queue = self.execution.prompt_queue();
        let mode = SendMode::new(busy, queue.is_some());
        let plan =
            (!conversation.plan().is_empty()).then(|| self.render_plan(p, cx).into_any_element());
        let config = (!conversation.config_options().is_empty()
            || self.configuration.error().is_some())
        .then(|| self.render_session_config(p, cx).into_any_element());

        let mut auxiliary = Vec::new();
        if let Some(permission) = self.execution.permission() {
            auxiliary.push(
                PermissionPrompt::new(
                    ("permission-motion", cx.entity_id()),
                    div()
                        .p_3()
                        .rounded(cx.theme().radius_lg)
                        .bg(p.bubble())
                        .child(
                            div()
                                .mb_2()
                                .font_weight(FontWeight::MEDIUM)
                                .child(permission.title().to_owned()),
                        )
                        .child(div().flex().flex_wrap().gap_2().children(
                            permission.options().iter().enumerate().map(|(index, option)| {
                                let id = option.option_id.clone();
                                Button::new(("permission", index))
                                    .label(option.name.clone())
                                    .small()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.choose_permission(id.clone(), cx)
                                    }))
                            }),
                        )),
                )
                .into_any_element(),
            );
        }
        auxiliary.push(self.render_execution_context(p, cx).into_any_element());
        if let Some(queue) = queue {
            auxiliary.push(queue.render(
                busy && !stopping,
                p,
                cx,
                cx.listener(|this, _, _, cx| this.toggle_prompt_queue(cx)),
                |id| {
                    cx.listener(move |this, _, window, cx| {
                        this.remove_queued_prompt(id, window, cx)
                    })
                },
            ));
        }
        auxiliary.extend(self.composer.render_attachments(
            p,
            cx,
            |id| {
                cx.listener(move |this, _, window, cx| this.open_attachment_preview(id, window, cx))
            },
            |id| {
                cx.listener(move |this, _, window, cx| {
                    this.composer.remove_attachment(id);
                    this.input().update(cx, |input, cx| input.focus(window, cx));
                    cx.notify();
                })
            },
        ));

        let buttons = ComposerButtons::new(
            cx.listener(|this, _, window, cx| this.send(window, cx)),
            cx.listener(|this, _, window, cx| this.choose_attachments(window, cx)),
        );
        #[cfg(target_os = "macos")]
        let buttons = match self.execution.session_id() {
            Some(id) if self.commands_available() => buttons
                .with_dictation(dictation::DictationButton::new(cx.weak_entity(), id.clone())),
            _ => buttons,
        };
        let buttons = if busy {
            buttons.with_stop(stopping, cx.listener(|this, _, window, cx| this.stop(window, cx)))
        } else {
            buttons
        };
        let view = cx.weak_entity();
        let paste_view = view.clone();
        let input = ComposerInput::new(self.input(), p, mode, buttons)
            .send_enabled(self.can_send(cx))
            .attachments_enabled(self.attachments_available())
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| {
                this.attach_paths(paths.0.iter().cloned(), window, cx);
            }))
            .on_paste(move |item, window, cx| {
                paste_view
                    .update(cx, |this, cx| this.paste_attachments(item, window, cx))
                    .unwrap_or(false)
            });
        let commands = self.composer.render_commands(
            conversation.available_commands(),
            self.commands_available(),
            self.execution.session_id().is_some(),
            p,
            cx,
            move |name, window, cx| {
                let _ = view.update(cx, |this, cx| this.select_command(name, window, cx));
            },
        );
        let input = composer_key_region(cx).children(commands).child(input);
        ComposerLayout::new(input, auxiliary).with_plan(plan).with_config(config).render(
            mode,
            self.send_key(cx),
            width,
            p,
            window,
        )
    }
}

fn composer_key_region(cx: &Context<SessionView>) -> Div {
    div()
        .relative()
        .flex_shrink_0()
        .flex()
        .flex_col()
        .gap_1()
        .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
            this.command_menu_action(CommandMenuAction::Previous, window, cx)
        }))
        .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
            this.command_menu_action(CommandMenuAction::Next, window, cx)
        }))
        .capture_action(cx.listener(|this, action: &Enter, window, cx| {
            if !this.input().read(cx).focus_handle(cx).is_focused(window)
                || this
                    .input()
                    .update(cx, |input, cx| input.marked_text_range(window, cx).is_some())
            {
                return;
            }
            if !action.shift && !action.secondary {
                this.command_menu_action(CommandMenuAction::Complete, window, cx);
                if window.default_prevented() {
                    return;
                }
            }
            if !action.shift && action.secondary == (this.send_key(cx) == SendKey::CommandEnter) {
                window.prevent_default();
                cx.stop_propagation();
                this.send(window, cx);
            }
        }))
        .capture_action(cx.listener(|this, _: &IndentInline, window, cx| {
            this.command_menu_action(CommandMenuAction::Complete, window, cx)
        }))
        .capture_action(cx.listener(|this, _: &Escape, window, cx| {
            this.command_menu_action(CommandMenuAction::Dismiss, window, cx)
        }))
}
