use std::ops::Range;
use std::sync::Arc;

use git2::{Diff, DiffLineType};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::diff::DiffSide;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::{Bounds, IntoElement, Styled, canvas, fill, point, size};

#[derive(Default)]
pub struct UnifiedOverview {
    rows: usize,
    changes: Vec<(DiffSide, Range<usize>)>,
}

impl UnifiedOverview {
    pub fn from_diff(diff: &Diff<'_>) -> Option<Self> {
        let mut overview = Self::default();
        diff.foreach(
            &mut |_, _| true,
            None,
            None,
            Some(&mut |_, _, line| {
                let side = match line.origin_value() {
                    DiffLineType::Addition => Some(DiffSide::Modified),
                    DiffLineType::Deletion => Some(DiffSide::Original),
                    DiffLineType::Context => None,
                    _ => return true,
                };
                let row = overview.rows;
                overview.rows += 1;
                if let Some(side) = side {
                    match overview.changes.last_mut() {
                        Some((last, range)) if *last == side && range.end == row => range.end += 1,
                        _ => overview.changes.push((side, row..row + 1)),
                    }
                }
                true
            }),
        )
        .ok()?;
        (!overview.changes.is_empty()).then_some(overview)
    }

    pub fn ruler(self: Arc<Self>) -> impl IntoElement {
        canvas(
            |_, _, _| (),
            move |bounds, (), window, cx| {
                let height = bounds.size.height;
                let theme = cx.theme();
                let row_height = window.rem_size() * (f32::from(theme.mono_font_size) / 16.) * 1.6;
                let scale = height / self.rows as f32;
                if bounds.is_empty() || scale >= row_height {
                    return;
                }
                let minimum = height.min(window.rem_size() / 8.);
                for (side, rows) in &self.changes {
                    let length = (scale * rows.len() as f32).clamp(minimum, height);
                    let top = (scale * rows.start as f32).min(height - length);
                    let mark = Bounds::new(
                        point(bounds.left(), bounds.top() + top),
                        size(bounds.size.width / 3., length),
                    );
                    let color = match side {
                        DiffSide::Original => theme.danger,
                        DiffSide::Modified => theme.success,
                    };
                    window.paint_quad(fill(mark, color));
                }
            },
        )
        .absolute()
        .right_0()
        .top_0()
        .bottom_0()
        .w(Scrollbar::width())
    }
}
