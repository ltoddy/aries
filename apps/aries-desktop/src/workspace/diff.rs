use gpui_kit::component::ActiveTheme;
use gpui_kit::component::diff::{
    Diff, DiffChangeIndicator, DiffHoverHighlight, DiffHunkSeparator, DiffState,
};
use gpui_kit::{App, Div, Entity, Styled, div};

pub fn diff_body(state: &Entity<DiffState>) -> Diff {
    Diff::new(state)
        .header_visible(false)
        .hunk_separator(DiffHunkSeparator::LineInfo)
        .change_indicator(DiffChangeIndicator::Bars)
        .hover_highlight(DiffHoverHighlight::Line)
}

pub fn diff_toolbar(cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .px_3()
        .py_1()
        .border_b_1()
        .border_color(cx.theme().border.opacity(0.5))
}
