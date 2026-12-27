use gpui_kit::component::button::Button;
use gpui_kit::component::input::{Editor, Escape, Search};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::tools as text;
use crate::workspace::files::file_view::status::file_language;
use crate::workspace::files::file_view::{
    CloseFile, CopyFile, FILE_VIEW_CONTEXT, FileLoadState, FileView, FindFile, NextMatch,
    PreviousMatch, SaveFile,
};
use crate::workspace::settings::typography;

impl FileView {
    pub fn render_content(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.state {
            FileLoadState::Text => Editor::new(&self.editor)
                .appearance(false)
                .bordered(false)
                .font_family(cx.theme().mono_font_family.clone())
                .text_size(typography::code_size())
                .aria_label(if self.save_error.is_some() {
                    text::content_autosave_paused()
                } else {
                    text::content_autosave()
                })
                .h_full()
                .w_full()
                .into_any_element(),
            FileLoadState::Image => {
                let Some(image) = self.image.as_ref() else {
                    return Empty.into_any_element();
                };
                let danger = cx.theme().danger;
                div()
                    .size_full()
                    .min_h_0()
                    .p_4()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        img(image.image.clone())
                            .max_w_full()
                            .max_h_full()
                            .object_fit(ObjectFit::Contain)
                            .with_fallback(move || {
                                div()
                                    .text_color(danger)
                                    .child(text::image_decode_failed())
                                    .into_any_element()
                            }),
                    )
                    .into_any_element()
            },
            FileLoadState::Loading => div()
                .flex()
                .items_center()
                .gap_2()
                .p_3()
                .text_color(cx.theme().muted_foreground)
                .child(Spinner::new().small())
                .child(text::reading_file())
                .into_any_element(),
            FileLoadState::Failed(error) => {
                let mut actions = div().flex().flex_wrap().gap_2();
                if error.can_open_externally() {
                    actions = actions.child(
                        Button::new("file-view-open-external")
                            .small()
                            .label(text::open_external())
                            .on_click(cx.listener(|this, _, _, cx| this.open_externally(cx))),
                    );
                }
                if error.is_retryable() {
                    actions = actions.child(
                        Button::new("file-view-retry")
                            .small()
                            .label(text::reload())
                            .on_click(cx.listener(|this, _, window, cx| this.reload(window, cx))),
                    );
                }
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .child(div().text_color(cx.theme().danger).child(error.to_string()))
                    .child(actions)
                    .into_any_element()
            },
            FileLoadState::Idle => div()
                .p_3()
                .text_color(cx.theme().muted_foreground)
                .child(text::choose_file())
                .into_any_element(),
        }
    }
}

impl Render for FileView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(target) = self.target.as_ref() else {
            return Empty.into_any_element();
        };
        let path = SharedString::from(target.path().display().to_string());
        div()
            .id("file-view")
            .key_context(FILE_VIEW_CONTEXT)
            .track_focus(&self.focus_handle)
            .capture_action(cx.listener(|this, _: &Search, window, cx| {
                this.search(window, cx);
                cx.stop_propagation();
            }))
            .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                this.dismiss(window, cx);
                cx.stop_propagation();
            }))
            .on_action(cx.listener(|this, _: &FindFile, window, cx| this.search(window, cx)))
            .on_action(cx.listener(|_, _: &CloseFile, _, cx| cx.emit(CloseFile::new())))
            .on_action(cx.listener(|this, _: &CopyFile, _, cx| this.copy_all(cx)))
            .on_action(cx.listener(|this, _: &SaveFile, window, cx| this.save(window, cx)))
            .on_action(cx.listener(|this, _: &NextMatch, _, cx| this.navigate_match(false, cx)))
            .on_action(cx.listener(|this, _: &PreviousMatch, _, cx| this.navigate_match(true, cx)))
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(div().flex_1().min_w_0().min_h_0().child(self.render_content(cx)))
            .when_some(
                self.save_error()
                    .or(self.refresh_error.as_deref())
                    .or(self.watch_error.as_deref())
                    .map(str::to_owned),
                |view, error| {
                    view.child(
                        div()
                            .flex_shrink_0()
                            .px_3()
                            .py_1()
                            .border_t_1()
                            .border_color(cx.theme().border)
                            .text_sm()
                            .text_color(cx.theme().danger)
                            .child(error),
                    )
                },
            )
            .child(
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
                    .child(
                        div()
                            .id("file-view-path")
                            .flex_1()
                            .min_w_24()
                            .truncate()
                            .child(path.clone())
                            .tooltip(move |window, cx| {
                                gpui_kit::component::tooltip::Tooltip::new(path.clone())
                                    .build(window, cx)
                            }),
                    )
                    .when(self.state.is_text(), |view| {
                        view.child(text::cursor_position(self.status.line, self.status.column))
                            .when(!self.status.selection.is_empty(), |view| {
                                view.child(text::selected_bytes(self.status.selection.len()))
                            })
                            .child(text::line_count(self.status.lines))
                            .child(text::spaces())
                            .child(match file_language(target.path()) {
                                "plaintext" => text::plain_text(),
                                language => language,
                            })
                    })
                    .when(self.state.is_image(), |view| {
                        view.when_some(self.image.as_ref(), |view, image| {
                            view.child(image.label)
                                .when_some(image.dimensions, |view, (width, height)| {
                                    view.child(format!("{width} × {height}"))
                                })
                                .child(format!("{:.1} KiB", image.bytes as f64 / 1024.))
                                .child(text::readonly_preview())
                        })
                    })
                    .when_some(self.document.as_ref(), |view, document| {
                        view.child(if document.bom { "UTF-8 BOM" } else { "UTF-8" })
                            .child(document.ending_label())
                    })
                    .when_some(self.feedback, |this, feedback| this.child(feedback())),
            )
            .into_any_element()
    }
}
