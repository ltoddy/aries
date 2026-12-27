use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::Editor;
use gpui_kit::component::resizable::{h_resizable, resizable_panel};
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme, Disableable, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::settings::typography;
use crate::workspace::skill_editor::{MarkdownModeKind, SaveSkill, SkillEditor, lifecycle};

impl Render for SkillEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loaded = self.original.is_some();
        let path: SharedString = self.location.display().to_string().into();
        let content = self.render_content(loaded, cx);
        div()
            .id("skill-editor")
            .key_context("SkillEditor")
            .track_focus(&self.focus_handle)
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &SaveSkill, _, cx| lifecycle::save(this, cx)))
            .child(self.render_toolbar(path, loaded, cx))
            .child(div().flex_1().min_h_0().min_w_0().child(content))
            .when_some(self.error.as_ref(), |view, error| {
                view.child(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .py_1()
                        .border_t_1()
                        .border_color(cx.theme().border)
                        .text_sm()
                        .text_color(cx.theme().danger)
                        .child(crate::error::details(error)),
                )
            })
            .child(self.render_status(loaded, cx))
    }
}

impl SkillEditor {
    fn render_content(&self, loaded: bool, cx: &Context<Self>) -> AnyElement {
        let source = div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .when(self.mode == MarkdownModeKind::Split, |view| {
                view.child(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(text::skill_source()),
                )
            })
            .child(
                div().flex_1().min_h_0().min_w_0().child(
                    Editor::new(&self.input)
                        .appearance(false)
                        .bordered(false)
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_size(typography::code_size())
                        .h_full()
                        .w_full()
                        .disabled(self.closing || !loaded)
                        .aria_label(text::skill_source_label()),
                ),
            );
        let preview = div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .when(self.mode == MarkdownModeKind::Split, |view| {
                view.child(
                    div()
                        .flex_shrink_0()
                        .px_3()
                        .py_1()
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(text::markdown_preview()),
                )
            })
            .child(
                div().flex_1().min_h_0().min_w_0().child(
                    TextView::markdown("skill-preview", self.preview.clone())
                        .size_full()
                        .p_3()
                        .map(typography::style_markdown)
                        .selectable(true)
                        .scrollable(true),
                ),
            );
        match self.mode {
            MarkdownModeKind::Editor => source.into_any_element(),
            MarkdownModeKind::Split => h_resizable("skill-editor-layout")
                .with_state(&self.layout)
                .child(
                    resizable_panel()
                        .size_range(cx.theme().font_size * 8. ..Pixels::MAX)
                        .child(source),
                )
                .child(
                    resizable_panel()
                        .size_range(cx.theme().font_size * 8. ..Pixels::MAX)
                        .child(preview),
                )
                .into_any_element(),
            MarkdownModeKind::Preview => preview.into_any_element(),
        }
    }

    fn render_toolbar(&self, path: SharedString, loaded: bool, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap_2()
            .px_3()
            .py_1()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                Button::new("skill-editor-back")
                    .small()
                    .ghost()
                    .icon(IconName::ArrowLeft)
                    .accessibility_label(text::back_to_extensions())
                    .tooltip(text::back_and_save())
                    .disabled(self.closing || (self.pending && !loaded))
                    .on_click(cx.listener(|this, _, _, cx| lifecycle::close(this, cx))),
            )
            .child(
                div()
                    .id("skill-editor-path")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .text_color(cx.theme().muted_foreground)
                    .child(path.clone())
                    .tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(path.clone()).build(window, cx)
                    }),
            )
            .child(
                div().flex().items_center().gap_1().children(
                    [
                        (
                            MarkdownModeKind::editor(),
                            "skill-mode-editor",
                            IconName::FilePenLine,
                            text::editor_only(),
                        ),
                        (
                            MarkdownModeKind::split(),
                            "skill-mode-split",
                            IconName::Columns2,
                            text::editor_and_preview(),
                        ),
                        (
                            MarkdownModeKind::preview(),
                            "skill-mode-preview",
                            IconName::Eye,
                            text::preview_only(),
                        ),
                    ]
                    .into_iter()
                    .map(|(mode, id, icon, label)| {
                        let selected = self.mode == mode;
                        Button::new(id)
                            .small()
                            .ghost()
                            .compact()
                            .icon(icon)
                            .accessibility_label(label)
                            .tooltip(label)
                            .selected(selected)
                            .when(selected, |button| {
                                button
                                    .bg(cx.theme().secondary)
                                    .text_color(cx.theme().secondary_foreground)
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.mode = mode;
                                this.focus(window, cx);
                                cx.notify();
                            }))
                    }),
                ),
            )
    }

    fn render_status(&self, loaded: bool, cx: &Context<Self>) -> Div {
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .flex_wrap()
            .gap_3()
            .px_3()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .when(loaded, |view| {
                view.child(if self.pending {
                    text::autosaving()
                } else if self.error.is_some() {
                    text::editor_autosave_failed()
                } else if self.dirty {
                    text::awaiting_autosave()
                } else {
                    text::saved()
                })
            })
            .when(self.pending && !loaded, |view| view.child(text::loading_skill()))
            .when(loaded && self.dirty && self.error.is_some() && !self.pending, |view| {
                view.child(
                    Button::new("retry-skill-autosave")
                        .small()
                        .ghost()
                        .icon(IconName::RefreshCw)
                        .accessibility_label(text::retry_autosave())
                        .tooltip(text::retry_autosave_shortcut())
                        .on_click(cx.listener(|this, _, _, cx| lifecycle::save(this, cx))),
                )
            })
            .when(!loaded && !self.pending, |view| {
                view.child(
                    Button::new("retry-skill-read").small().label(text::reload()).on_click(
                        cx.listener(|this, _, window, cx| lifecycle::load(this, window, cx)),
                    ),
                )
            })
    }
}
