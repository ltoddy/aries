use std::ops::Range;

use gpui_kit::component::diff::{DiffLinePosition, DiffLineRange, DiffSide};
use gpui_kit::component::input::{EditorState, GutterColumn, InputHitArea, RopeExt};
use gpui_kit::{
    App, Context, Div, Focusable, InteractiveElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Window, point,
};

use crate::workspace::git::diff_view::continuous::{
    ContinuousDiff, ContinuousSelection, SIDES, index,
};

#[derive(Default)]
pub struct SelectionState {
    observed: [(Range<usize>, bool); 2],
    gutter_drag: Option<GutterDrag>,
}

#[derive(Clone, Copy)]
struct GutterDrag {
    side: DiffSide,
    anchor: usize,
    x: Pixels,
}

impl GutterDrag {
    fn new(side: DiffSide, anchor: usize, x: Pixels) -> Self {
        Self { side, anchor, x }
    }
}

fn hit_row(editor: &EditorState, at: Point<Pixels>, count: usize) -> Option<(usize, InputHitArea)> {
    if !editor.input_bounds().contains(&at) {
        return None;
    }
    let hit = editor.hit_test(at)?;
    let row = hit.row?;
    if hit.spacer || row >= count {
        return None;
    }
    let bounds = editor.row_bounds(row)?;
    (bounds.top()..bounds.bottom()).contains(&at.y).then_some((row, hit.area))
}

impl ContinuousDiff {
    fn hit(&self, at: Point<Pixels>, cx: &App) -> Option<(DiffSide, usize, InputHitArea)> {
        SIDES.into_iter().find_map(|side| {
            let (row, area) = hit_row(self.editor(side).read(cx), at, self.rows[index(side)])?;
            match area {
                InputHitArea::Text { .. }
                | InputHitArea::Gutter { column: Some(GutterColumn::LineNumbers), .. } => {
                    Some((side, row, area))
                },
                InputHitArea::Gutter { column: Some(GutterColumn::Icons), .. } => {
                    let changes = self.document.changes();
                    let ix = changes.partition_point(|band| band.rows(side).end <= row);
                    changes.get(ix)?.rows(side).contains(&row).then_some((side, row, area))
                },
                _ => None,
            }
        })
    }

    fn position(&self, side: DiffSide, row: usize) -> DiffLinePosition {
        DiffLinePosition::new(self.path.clone(), side, row + 1)
    }

    pub fn icon_position_at(&self, at: Point<Pixels>, cx: &App) -> Option<DiffLinePosition> {
        let (side, row, InputHitArea::Gutter { column: Some(GutterColumn::Icons), .. }) =
            self.hit(at, cx)?
        else {
            return None;
        };
        Some(self.position(side, row))
    }

    fn native_selection(&self, side: DiffSide, cx: &App) -> Option<ContinuousSelection> {
        let state = self.editor(side).read(cx);
        let range = state.selected_range();
        let text = state.text();
        let first = text.offset_to_point(range.start).row;
        if first >= self.rows[index(side)] {
            return None;
        }
        if range.is_empty() {
            return Some(ContinuousSelection::new(self.position(side, first), None));
        }
        let last = text.offset_to_point(range.end - 1).row;
        let (anchor, head) =
            if state.is_selection_reversed() { (last, first) } else { (first, last) };
        let lines = DiffLineRange::new(self.path.clone(), side, anchor + 1, head + 1);
        Some(ContinuousSelection::new(self.position(side, head), Some(lines)))
    }

    pub fn selection_at(&self, at: Point<Pixels>, cx: &App) -> Option<ContinuousSelection> {
        let (side, row, area) = self.hit(at, cx)?;
        if self.active == side
            && let Some(selection) = self.native_selection(side, cx)
            && let Some(lines) = selection.lines()
        {
            let selected = match area {
                InputHitArea::Text { offset, .. } => {
                    self.editor(side).read(cx).selected_range().contains(&offset)
                },
                InputHitArea::Gutter { column: Some(GutterColumn::LineNumbers), .. } => {
                    (lines.start().min(lines.end())..=lines.start().max(lines.end()))
                        .contains(&(row + 1))
                },
                _ => false,
            };
            if selected {
                return Some(ContinuousSelection::new(
                    self.position(side, row),
                    Some(lines.clone()),
                ));
            }
        }
        let lines = DiffLineRange::new(self.path.clone(), side, row + 1, row + 1);
        Some(ContinuousSelection::new(self.position(side, row), Some(lines)))
    }

    fn publish(&mut self, side: DiffSide, cx: &mut Context<Self>) {
        let state = self.editor(side).read(cx);
        self.selection.observed[index(side)] =
            (state.selected_range(), state.is_selection_reversed());
        cx.emit(self.native_selection(side, cx));
    }

    fn select_rows(&mut self, side: DiffSide, anchor: usize, head: usize, cx: &mut Context<Self>) {
        let state = self.editor(side).read(cx);
        let text = state.text();
        let range =
            text.line_start_offset(anchor.min(head))..text.line_start_offset(anchor.max(head) + 1);
        let reversed = head < anchor;
        if range != state.selected_range() || reversed != state.is_selection_reversed() {
            self.editor(side).update(cx, |state, cx| {
                state.set_selected_range_with_direction(range, reversed, cx)
            });
        }
        self.publish(side, cx);
    }

    fn mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.selection.gutter_drag = None;
        if event.button != MouseButton::Left {
            return;
        }
        let Some((side, row, InputHitArea::Gutter { column: Some(GutterColumn::LineNumbers), .. })) =
            self.hit(event.position, cx)
        else {
            return;
        };
        let anchor = if event.modifiers.shift && side == self.active {
            self.native_selection(side, cx)
                .map(|s| s.lines().map_or(s.position().line(), DiffLineRange::start) - 1)
                .unwrap_or(row)
        } else {
            row
        };
        self.active = side;
        self.selection.gutter_drag = Some(GutterDrag::new(side, anchor, event.position.x));
        self.editor(side).focus_handle(cx).focus(window, cx);
        self.select_rows(side, anchor, row, cx);
        window.prevent_default();
        cx.stop_propagation();
    }

    fn drag_to(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = self.selection.gutter_drag else { return };
        let state = self.editor(drag.side).read(cx);
        let Some((row, _)) = hit_row(state, point(drag.x, at.y), self.rows[index(drag.side)])
        else {
            return;
        };
        if self
            .native_selection(drag.side, cx)
            .is_none_or(|selection| selection.position().line() != row + 1)
        {
            self.select_rows(drag.side, drag.anchor, row, cx);
        }
    }
}

pub fn observe(
    view: &mut ContinuousDiff,
    side: DiffSide,
    window: &Window,
    cx: &mut Context<ContinuousDiff>,
) {
    let state = view.editor(side).read(cx);
    let current = (state.selected_range(), state.is_selection_reversed());
    let focused = state.focus_handle(cx).is_focused(window);
    if focused {
        view.active = side;
    }
    let seen = &mut view.selection.observed[index(side)];
    if *seen != current {
        *seen = current;
        if focused {
            cx.emit(view.native_selection(side, cx));
        }
    }
}

pub fn bind(body: Div, cx: &Context<ContinuousDiff>) -> Div {
    body.capture_any_mouse_down(cx.listener(ContinuousDiff::mouse_down))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|view, event: &MouseDownEvent, window, cx| {
                if let Some((side, _, InputHitArea::Text { .. })) = view.hit(event.position, cx)
                    && view.editor(side).focus_handle(cx).is_focused(window)
                {
                    view.active = side;
                    view.publish(side, cx);
                }
            }),
        )
        .on_mouse_move(cx.listener(|view, event: &MouseMoveEvent, _, cx| {
            if event.dragging() {
                view.drag_to(event.position, cx);
            } else {
                view.selection.gutter_drag = None;
            }
        }))
        .capture_any_mouse_up(cx.listener(|view, event: &MouseUpEvent, _, cx| {
            if event.button == MouseButton::Left {
                view.drag_to(event.position, cx);
                view.selection.gutter_drag = None;
            }
        }))
        .on_mouse_up_out(
            MouseButton::Left,
            cx.listener(|view, _, _, _| view.selection.gutter_drag = None),
        )
}
