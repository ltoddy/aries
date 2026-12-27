use aries_settings::ModelConfig;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::settings as text;
use crate::workspace::settings::state::models::{ModelDraft, ModelSettings};

impl Render for ModelSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .min_w_0()
            .text_sm()
            .text_color(cx.theme().foreground)
            .when_some(self.focus.as_ref(), |page, focus| page.track_focus(&focus.page))
            .child(match &self.draft {
                Some(draft) => self.render_editor(draft, cx),
                None => self.render_list(cx),
            })
    }
}

impl ModelSettings {
    fn render_list(&self, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let disabled = self.editable_setting().is_none();
        let add = Button::new("add-model")
            .label(text::add_model_action())
            .small()
            .disabled(disabled)
            .when_some(self.focus.as_ref(), |button, focus| button.track_focus(&focus.add))
            .on_click(cx.listener(|this, _, window, cx| this.open_draft(None, window, cx)));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(text::models()))
                    .child(add),
            )
            .child(div().text_xs().text_color(theme.muted_foreground).child(text::models_hint()))
            .children(self.render_feedback(cx))
            .when(matches!(self.feedback, Some(Err(_))), |list| {
                list.child(
                    div().child(
                        Button::new("reload-models")
                            .label(text::reload())
                            .small()
                            .disabled(self.progress.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.focus_add(window, cx);
                                this.open(cx);
                            })),
                    ),
                )
            })
            .when_some(self.setting.as_ref(), |list, setting| {
                list.child(
                    div()
                        .rounded(theme.radius_tokens().lg)
                        .bg(theme.group_box)
                        .when(!setting.has_models(), |group| {
                            group.child(
                                div()
                                    .p_3()
                                    .text_color(theme.muted_foreground)
                                    .child(text::no_models()),
                            )
                        })
                        .children(setting.models().enumerate().map(|(ix, config)| {
                            self.render_row(
                                config,
                                setting.active_key() == Some(config.key()),
                                ix != 0,
                                cx,
                            )
                        })),
                )
            })
    }

    fn render_row(
        &self,
        config: &ModelConfig,
        is_default: bool,
        separated: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let disabled = self.editable_setting().is_none();
        let label = config.unique_key();
        let edit = (config.provider.clone(), config.model.clone());
        let (default_provider, default_model) = edit.clone();
        let (delete_provider, delete_model) = edit.clone();
        let (edit_provider, edit_model) = edit;
        div()
            .id(SharedString::from(format!(
                "settings-model:{}:{label}",
                config.provider.as_str().len()
            )))
            .flex()
            .items_center()
            .gap_3()
            .mx_3()
            .py_2()
            .when(separated, |row| row.border_t_1().border_color(theme.border))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(config.model.clone()),
                            )
                            .when(is_default, |row| {
                                row.child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(theme.muted_foreground)
                                        .child(text::default_model_badge()),
                                )
                            }),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_xs()
                            .text_color(theme.muted_foreground)
                            .child(config.provider.to_string()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .gap_1()
                    .child(
                        Button::new("set-default")
                            .ghost()
                            .small()
                            .label(text::set_default())
                            .accessibility_label(text::set_default_model(&label))
                            .disabled(disabled || is_default)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.set_default(&default_provider, &default_model, window, cx);
                            })),
                    )
                    .child(
                        Button::new("edit")
                            .ghost()
                            .small()
                            .label(text::edit_action())
                            .accessibility_label(text::edit_model(&label))
                            .disabled(disabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.open_draft(Some((&edit_provider, &edit_model)), window, cx);
                            })),
                    )
                    .child(
                        Button::new("delete")
                            .ghost()
                            .small()
                            .label(text::delete_action())
                            .accessibility_label(text::delete_model(label))
                            .disabled(disabled)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.confirm_delete(&delete_provider, &delete_model, window, cx);
                            })),
                    ),
            )
            .into_any_element()
    }

    fn render_editor(&self, draft: &ModelDraft, cx: &Context<Self>) -> Div {
        let theme = cx.theme();
        let disabled = self.progress.is_some();
        let heading = match &draft.original {
            Some(original) => text::edit_model_title(original.unique_key()),
            None => text::add_model().to_owned(),
        };
        let form = draft.form.read(cx).render(
            disabled,
            cx,
            cx.listener(|this, ix, window, cx| {
                if this.progress.is_none()
                    && let Some(draft) = &this.draft
                {
                    draft.form.update(cx, |form, cx| form.set_provider(*ix, window, cx));
                    this.feedback = None;
                    cx.notify();
                }
            }),
        );
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(heading))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_3()
                    .rounded(theme.radius_tokens().lg)
                    .bg(theme.group_box)
                    .child(form)
                    .children(self.render_feedback(cx))
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_2()
                            .child(
                                Button::new("cancel-model-draft")
                                    .label(text::cancel())
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.cancel_draft(window, cx);
                                    })),
                            )
                            .child(
                                Button::new("save-model-draft")
                                    .primary()
                                    .label(text::save())
                                    .disabled(disabled)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.save_draft(window, cx);
                                    })),
                            ),
                    ),
            )
    }

    fn render_feedback(&self, cx: &App) -> Option<Div> {
        let theme = cx.theme();
        if let Some(progress) = self.progress {
            return Some(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_color(theme.muted_foreground)
                    .child(Spinner::new().small())
                    .child(progress()),
            );
        }
        Some(match self.feedback.as_ref()? {
            Ok(message) => div().text_color(theme.muted_foreground).child(message()),
            Err(message) => div().text_color(theme.danger).child(message()),
        })
    }
}
