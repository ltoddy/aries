use std::ops::Range;
use std::sync::Arc;

use gpui_kit::component::ActiveTheme;
use gpui_kit::component::diff::DiffSide;
use gpui_kit::component::input::EditorState;
use gpui_kit::{
    Bounds, Entity, IntoElement, Path, PathBuilder, Pixels, Styled, canvas, fill, point, px, size,
};

use crate::workspace::git::diff_view::continuous::document::{ChangeBand, ContinuousDocument};

pub fn connector(
    document: Arc<ContinuousDocument>,
    original: Entity<EditorState>,
    modified: Entity<EditorState>,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            let original = original.read(cx);
            let modified = modified.read(cx);
            let (Some(left), Some(right)) =
                (original.visible_row_range(), modified.visible_row_range())
            else {
                return;
            };
            let mut mask = window.content_mask();
            mask.bounds = bounds.intersect(&mask.bounds);
            if mask.bounds.is_empty() {
                return;
            }

            let changes = visible_changes(document.changes(), left, right);
            let theme = cx.theme();
            window.with_content_mask(Some(mask), |window| {
                for change in changes {
                    let old = change.rows(DiffSide::Original);
                    let new = change.rows(DiffSide::Modified);
                    let color = if old.is_empty() {
                        theme.success
                    } else if new.is_empty() {
                        theme.danger
                    } else {
                        theme.info
                    };
                    let (Some(left), Some(right)) = (band_y(original, old), band_y(modified, new))
                    else {
                        continue;
                    };
                    if let Some(path) = clipped_band(bounds, mask.bounds, left, right) {
                        window.paint_path(path, color.opacity(0.24));
                    }
                }
            });
        },
    )
    .w_12()
    .flex_shrink_0()
    .h_full()
}

pub fn boundary_lines(
    document: Arc<ContinuousDocument>,
    side: DiffSide,
    editor: Entity<EditorState>,
) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, (), window, cx| {
            let editor = editor.read(cx);
            let Some(visible) = editor.visible_row_range() else { return };
            let clip =
                bounds.intersect(&editor.input_bounds()).intersect(&window.content_mask().bounds);
            let height = px(1.);
            if clip.is_empty() || clip.size.height < height {
                return;
            }
            let (other, color) = match side {
                DiffSide::Original => (DiffSide::Modified, cx.theme().success),
                DiffSide::Modified => (DiffSide::Original, cx.theme().danger),
            };
            let changes = document.changes();
            let first = changes.partition_point(|band| band.rows(side).start < visible.start);
            for band in &changes[first..] {
                let rows = band.rows(side);
                if rows.start > visible.end {
                    break;
                }
                if !rows.is_empty() || band.rows(other).is_empty() {
                    continue;
                }
                let Some(y) = painted_boundary_y(editor, rows.start) else { continue };
                if (clip.top()..=clip.bottom()).contains(&y) {
                    let top = (y - height * 0.5).clamp(clip.top(), clip.bottom() - height);
                    let line = Bounds::new(point(clip.left(), top), size(clip.size.width, height));
                    window.paint_quad(fill(line, color.opacity(0.4)));
                }
            }
        },
    )
    .absolute()
    .inset_0()
}

fn painted_boundary_y(editor: &EditorState, row: usize) -> Option<Pixels> {
    editor
        .row_bounds(row)
        .map(|bounds| bounds.top())
        .or_else(|| editor.row_bounds(row.checked_sub(1)?).map(|bounds| bounds.bottom()))
}

pub fn row_boundary_y(editor: &EditorState, row: usize) -> Option<Pixels> {
    let map = editor.display_map();
    if row > map.buffer_line_count() || map.display_row_count() == 0 {
        return None;
    }
    if let Some(y) = painted_boundary_y(editor, row) {
        return Some(y);
    }
    let display_boundary =
        row.checked_sub(1).map_or(0, |prev| map.buffer_line_to_display_row(prev) + 1);
    let height = f64::from(f32::from(editor.line_height()?));
    let local_y = display_boundary as f64 * height + editor.scroll_y_f64();
    Some(editor.text_bounds()?.top() + px(local_y as f32))
}

fn band_y(editor: &EditorState, rows: Range<usize>) -> Option<Range<Pixels>> {
    let start = row_boundary_y(editor, rows.start)?;
    let end = if rows.is_empty() { start } else { row_boundary_y(editor, rows.end)? };
    Some(start..end)
}

fn visible_changes(
    changes: &[ChangeBand],
    original: Range<usize>,
    modified: Range<usize>,
) -> &[ChangeBand] {
    let first = changes.partition_point(|change| {
        change.rows(DiffSide::Original).end < original.start
            && change.rows(DiffSide::Modified).end < modified.start
    });
    let remaining = &changes[first..];
    let count = remaining.partition_point(|change| {
        change.rows(DiffSide::Original).start <= original.end
            || change.rows(DiffSide::Modified).start <= modified.end
    });
    &remaining[..count]
}

fn clipped_band(
    bounds: Bounds<Pixels>,
    clip: Bounds<Pixels>,
    left: Range<Pixels>,
    right: Range<Pixels>,
) -> Option<Path> {
    let top = clip.top();
    let bottom = clip.bottom();
    if left.end.max(right.end) <= top
        || left.start.min(right.start) >= bottom
        || (left.is_empty() && right.is_empty())
    {
        return None;
    }
    let corners = [
        point(bounds.left(), left.start),
        point(bounds.right(), right.start),
        point(bounds.right(), right.end),
        point(bounds.left(), left.end),
    ];
    let mut path = PathBuilder::fill();
    let mut started = false;
    let mut vertex = |p| {
        if started {
            path.line_to(p);
        } else {
            path.move_to(p);
            started = true;
        }
    };
    let mut from = corners[3];
    for to in corners {
        let edges = if from.y < to.y { [top, bottom] } else { [bottom, top] };
        for y in edges {
            if from.y.min(to.y) < y && y < from.y.max(to.y) {
                let t = (y - from.y) / (to.y - from.y);
                vertex(point(from.x + (to.x - from.x) * t, y));
            }
        }
        if (top..=bottom).contains(&to.y) {
            vertex(to);
        }
        from = to;
    }
    path.close();
    path.build().ok()
}
