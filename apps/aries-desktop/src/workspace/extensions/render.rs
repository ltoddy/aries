use std::path::Path;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::scroll::{ScrollableElement, ScrollbarHandle};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, Selectable, Sizable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::workspace as text;
use crate::workspace::extensions::{
    CATEGORIES, CATEGORY_DESCRIPTIONS, CATEGORY_ICONS, ENTRY_HEIGHT, ExtensionEntry, ExtensionsView,
};

impl ExtensionsView {
    pub fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let directory =
            self.directory.as_deref().map(|path| path.display().to_string()).unwrap_or_default();
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap_3()
            .px_3()
            .py_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(text::extensions()))
            .child(
                div()
                    .id("extensions-project")
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(directory.clone())
                    .tooltip(move |window, cx| Tooltip::new(directory.clone()).build(window, cx)),
            )
    }

    pub fn render_navigation(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(rems(10.5))
            .min_w(rems(8.5))
            .max_w(relative(0.3))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .gap_2()
            .px_3()
            .py_4()
            .child(
                div()
                    .px_2()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(text::local_extensions()),
            )
            .child(div().flex().flex_col().gap_1().children(CATEGORIES.iter().enumerate().map(
                |(ix, label)| {
                    let label = label();
                    let count = self.data.as_ref().map(|data| data.groups[ix].len());
                    Button::new(("extension-category", ix))
                        .ghost()
                        .small()
                        .w_full()
                        .justify_start()
                        .selected(self.category == ix)
                        .rounded(cx.theme().radius_tokens().md)
                        .accessibility_label(label)
                        .when(self.category == ix, |button| {
                            button
                                .bg(cx.theme().secondary)
                                .text_color(cx.theme().secondary_foreground)
                                .font_weight(FontWeight::SEMIBOLD)
                        })
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .w_full()
                                .gap_2()
                                .child(Icon::new(CATEGORY_ICONS[ix]).size_4())
                                .child(div().flex_1().min_w_0().truncate().child(label))
                                .when_some(count, |row, count| {
                                    row.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(count.to_string()),
                                    )
                                }),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.category = ix;
                            cx.notify();
                        }))
                },
            )))
    }

    pub fn render_content_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .gap_3()
            .px_4()
            .py_3()
            .border_b_1()
            .border_color(cx.theme().border)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div().font_weight(FontWeight::SEMIBOLD).child(CATEGORIES[self.category]()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(CATEGORY_DESCRIPTIONS[self.category]()),
                    ),
            )
            .child(
                Button::new("refresh-extensions")
                    .ghost()
                    .small()
                    .label(if self.loading { text::reading() } else { text::refresh() })
                    .icon(IconName::RefreshCw)
                    .loading(self.loading)
                    .on_click(cx.listener(|this, _, window, cx| this.refresh(window, cx))),
            )
    }

    pub fn scroll_entries(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.data.as_ref().is_none_or(|data| data.groups[self.category].is_empty()) {
            return;
        }
        let key = &event.keystroke;
        if key.modifiers.platform
            || key.modifiers.control
            || key.modifiers.alt
            || key.modifiers.shift
        {
            return;
        }
        let scroll = &self.scroll[self.category];
        let viewport = scroll.viewport_bounds().size.height;
        let maximum = (scroll.content_size().height - viewport).max(Pixels::ZERO);
        let mut offset = scroll.offset();
        let step = window.rem_size() * ENTRY_HEIGHT;
        offset.y = match key.key.as_str() {
            "up" => offset.y + step,
            "down" => offset.y - step,
            "pageup" => offset.y + viewport,
            "pagedown" => offset.y - viewport,
            "home" => Pixels::ZERO,
            "end" => -maximum,
            _ => return,
        }
        .clamp(-maximum, Pixels::ZERO);
        scroll.set_offset(offset);
        self.list_focus.focus(window, cx);
        cx.stop_propagation();
        cx.notify();
    }

    pub fn render_entries(&self, cx: &mut Context<Self>) -> AnyElement {
        let count = self.data.as_ref().map(|data| data.groups[self.category].len());
        if count.is_none_or(|count| count == 0) {
            let (title, description) = if self.loading {
                (text::loading_extensions().to_owned(), text::reading_definitions())
            } else if self.error.is_some() {
                (text::extensions_failed().to_owned(), text::refresh_to_retry())
            } else {
                (
                    text::no_extensions(CATEGORIES[self.category]().to_lowercase()),
                    text::add_extension_hint(),
                )
            };
            return div()
                .size_full()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .text_center()
                .gap_2()
                .p_6()
                .child(
                    div()
                        .text_color(cx.theme().muted_foreground)
                        .child(Icon::new(CATEGORY_ICONS[self.category]).size_6()),
                )
                .child(div().font_weight(FontWeight::MEDIUM).child(title))
                .child(div().text_xs().text_color(cx.theme().muted_foreground).child(description))
                .into_any_element();
        }
        let owner = cx.entity();
        let category = self.category;
        uniform_list(
            ("extension-list", category),
            count.unwrap_or_default(),
            move |range, _, cx| {
                let view = owner.read(cx);
                let Some(data) = &view.data else { return Vec::new() };
                range
                    .filter_map(|ix| data.groups[category].get(ix))
                    .map(|entry| {
                        let owner = owner.downgrade();
                        render_extension_row(
                            entry,
                            view.directory.as_deref(),
                            cx,
                            move |path, window, cx| {
                                let _ =
                                    owner.update(cx, |view, cx| view.edit_skill(path, window, cx));
                            },
                        )
                    })
                    .collect()
            },
        )
        .track_scroll(&self.scroll[self.category])
        .size_full()
        .into_any_element()
    }
}

fn render_extension_row(
    entry: &Arc<ExtensionEntry>,
    directory: Option<&Path>,
    cx: &App,
    on_edit_skill: impl Fn(&Path, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let location = entry.location.clone();
    let description = entry.description();
    let metadata = SharedString::from(entry.metadata());
    let display_path = directory
        .and_then(|directory| entry.path.strip_prefix(directory).ok())
        .unwrap_or(&entry.path)
        .display()
        .to_string();
    let action = if entry.is_skill() {
        let path = entry.path.clone();
        Button::new("edit-skill")
            .ghost()
            .small()
            .label(text::edit())
            .accessibility_label(text::edit_named(&entry.name))
            .on_click(move |_, window, cx| on_edit_skill(&path, window, cx))
    } else {
        let title = entry.name.clone();
        let entry = entry.clone();
        Button::new("extension-details")
            .small()
            .ghost()
            .label(text::details())
            .accessibility_label(text::view_details(&entry.name))
            .on_click(move |_, window, cx| {
                let title = title.clone();
                let entry = entry.clone();
                window.open_dialog(cx, move |dialog, _, cx| {
                    dialog.title(title.clone()).centered().width(cx.theme().font_size * 40.).child(
                        div()
                            .id("extension-details-content")
                            .max_h(rems(28.))
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .child(entry.details()),
                    )
                });
            })
    };
    div()
        .id(entry.location.clone())
        .w_full()
        .h(rems(ENTRY_HEIGHT))
        .line_height(rems(1.25))
        .min_w_0()
        .px_4()
        .py_3()
        .hover(|row| row.bg(cx.theme().muted.opacity(0.4)))
        .flex()
        .flex_col()
        .gap_1()
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .child(summary(&entry.name)),
                )
                .child(action),
        )
        .child(
            div()
                .id("extension-description")
                .truncate()
                .text_color(cx.theme().muted_foreground)
                .child(summary(&description))
                .tooltip(move |window, cx| Tooltip::new(description.clone()).build(window, cx)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_3()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .when(!metadata.is_empty(), |row| {
                    row.child(
                        div()
                            .id("extension-metadata")
                            .max_w(relative(0.5))
                            .truncate()
                            .child(summary(&metadata))
                            .tooltip(move |window, cx| {
                                Tooltip::new(metadata.clone()).build(window, cx)
                            }),
                    )
                })
                .child(
                    div()
                        .id("extension-location")
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(summary(&display_path))
                        .tooltip(move |window, cx| {
                            Tooltip::new(location.clone()).build(window, cx)
                        }),
                ),
        )
        .into_any_element()
}

fn summary(text: impl AsRef<str>) -> String {
    text.as_ref()
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

impl Render for ExtensionsView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if let Some(editor) = &self.editor {
            return div().id("extensions-page").size_full().child(editor.clone());
        }
        div()
            .id("extensions-page")
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .text_sm()
            .bg(cx.theme().muted.opacity(0.25))
            .text_color(cx.theme().foreground)
            .child(self.render_header(cx))
            .child(
                div()
                    .flex()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(self.render_navigation(cx))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .min_h_0()
                            .mr_1p5()
                            .mb_1p5()
                            .flex()
                            .flex_col()
                            .bg(cx.theme().background)
                            .rounded(cx.theme().radius_tokens().lg)
                            .overflow_hidden()
                            .child(self.render_content_header(cx))
                            .when_some(self.error.as_ref(), |content, error| {
                                content.child(
                                    div()
                                        .px_4()
                                        .py_2()
                                        .text_xs()
                                        .text_color(cx.theme().danger)
                                        .child(text::extensions_error(crate::error::details(
                                            error,
                                        ))),
                                )
                            })
                            .child(
                                div()
                                    .id("extension-list-viewport")
                                    .relative()
                                    .flex_1()
                                    .min_h_0()
                                    .min_w_0()
                                    .track_focus(&self.list_focus)
                                    .aria_label(text::extension_list(CATEGORIES[self.category]()))
                                    .aria_description(text::extension_navigation())
                                    .border_1()
                                    .border_color(cx.theme().transparent)
                                    .focus_visible(|style| style.border_color(cx.theme().ring))
                                    .on_key_down(cx.listener(Self::scroll_entries))
                                    .child(self.render_entries(cx))
                                    .when(
                                        self.data.as_ref().is_some_and(|data| {
                                            !data.groups[self.category].is_empty()
                                        }),
                                        |list| list.vertical_scrollbar(&self.scroll[self.category]),
                                    ),
                            )
                            .child(
                                div()
                                    .flex_shrink_0()
                                    .px_4()
                                    .py_2()
                                    .border_t_1()
                                    .border_color(cx.theme().border)
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(text::extension_list_hint()),
                            ),
                    ),
            )
    }
}
