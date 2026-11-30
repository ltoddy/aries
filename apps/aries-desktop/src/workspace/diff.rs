use gpui_kit::Entity;
use gpui_kit::component::diff::{
    Diff, DiffChangeIndicator, DiffHoverHighlight, DiffHunkSeparator, DiffState,
};

pub fn diff_body(state: &Entity<DiffState>) -> Diff {
    Diff::new(state)
        .header_visible(false)
        .hunk_separator(DiffHunkSeparator::LineInfo)
        .change_indicator(DiffChangeIndicator::Bars)
        .hover_highlight(DiffHoverHighlight::Line)
}
