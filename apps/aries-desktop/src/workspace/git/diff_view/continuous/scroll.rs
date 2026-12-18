use gpui_kit::component::diff::{DiffLinePosition, DiffSide};
use gpui_kit::component::input::{DisplayMap, EditorState, Position};
use gpui_kit::{Context, Pixels, Window};

use crate::workspace::git::diff_view::continuous::{ContinuousDiff, SIDES, index, opposite};

const SCROLL_EPSILON: f64 = 0.01;

pub struct ScrollLink {
    offsets: [f64; 2],
    layouts: [Option<Viewport>; 2],
    leader: DiffSide,
    reveal: Option<[f64; 2]>,
}

impl ScrollLink {
    pub fn new(leader: DiffSide) -> Self {
        Self { offsets: [0.; 2], layouts: [None; 2], leader, reveal: None }
    }
}

fn pixels(value: Pixels) -> f64 {
    f64::from(f32::from(value))
}

fn source_at(map: &DisplayMap, display: f64, count: usize) -> f64 {
    let row = display.floor() as usize;
    if row >= map.display_row_count() {
        return count as f64;
    }
    let first = map.display_row_to_buffer_line(row).min(count);
    let next = next_source(map, row, count);
    first as f64 + display.fract() * (next - first) as f64
}

fn next_source(map: &DisplayMap, display: usize, count: usize) -> usize {
    if display + 1 < map.display_row_count() {
        map.display_row_to_buffer_line(display + 1).min(count)
    } else {
        count
    }
}

fn display_at(map: &DisplayMap, source: f64, count: usize) -> f64 {
    let source = source.clamp(0., count as f64);
    let row = source.floor() as usize;
    if row >= map.buffer_line_count() {
        return map.display_row_count() as f64;
    }
    let display = map.buffer_line_to_display_row(row);
    let first = map.display_row_to_buffer_line(display);
    let span = next_source(map, display, count).saturating_sub(first).max(1);
    display as f64 + (source - first as f64) / span as f64
}

#[derive(Clone, Copy, PartialEq)]
struct Viewport {
    projection: usize,
    line_height: f64,
    height: f64,
    content_height: f64,
}

impl Viewport {
    fn new(editor: &EditorState) -> Option<Self> {
        let line_height = pixels(editor.line_height()?);
        let height = pixels(editor.input_bounds().size.height);
        (line_height > 0. && height > 0. && editor.display_map().display_row_count() > 0).then(
            || Self {
                projection: editor.display_map().version(),
                line_height,
                height,
                content_height: editor.content_height_f64(),
            },
        )
    }
}

pub fn observe(view: &mut ContinuousDiff, side: DiffSide, cx: &mut Context<ContinuousDiff>) {
    let i = index(side);
    let state = view.editor(side).read(cx);
    let geometry = Viewport::new(state);
    let y = state.scroll_y_f64();
    let previous = view.scroll.offsets[i];
    let moved = (y - previous).abs() > SCROLL_EPSILON;
    let resized = geometry != view.scroll.layouts[i];
    if !moved && !resized {
        return;
    }
    view.scroll.layouts[i] = geometry;
    if moved {
        if (y - clamp_y(state, previous)).abs() > SCROLL_EPSILON {
            view.scroll.reveal = None;
        }
        view.scroll.offsets[i] = y;
        if view.scroll.reveal.is_none() {
            view.scroll.leader = side;
        }
    }
    if view.scroll.reveal.is_none() && (moved || view.scroll.offsets != [0.; 2]) {
        let source = view.scroll.leader;
        let target = opposite(source);
        let from = view.editor(source).read(cx);
        let to = view.editor(target).read(cx);
        if let (Some(source_view), Some(target_view)) = (Viewport::new(from), Viewport::new(to)) {
            let top = (-from.scroll_y_f64() / source_view.line_height).max(0.);
            let anchor = source_at(from.display_map(), top, view.rows[index(source)]);
            let mapped = view.document.opposite_row(source, anchor);
            let target_y = -display_at(to.display_map(), mapped, view.rows[index(target)])
                * target_view.line_height;
            set_offset(view, target, target_y, cx);
        }
    }
    cx.notify();
}

fn clamp_y(state: &EditorState, y: f64) -> f64 {
    let limit = (pixels(state.input_bounds().size.height) - state.content_height_f64()).min(0.);
    y.clamp(limit, 0.)
}

fn set_offset(view: &mut ContinuousDiff, side: DiffSide, y: f64, cx: &mut Context<ContinuousDiff>) {
    let editor = view.editor(side);
    let state = editor.read(cx);
    let delta = clamp_y(state, y) - state.scroll_y_f64();
    if delta.abs() > SCROLL_EPSILON {
        let applied = editor.update(cx, |state, cx| {
            state.scroll_by_y_f64(delta, cx);
            state.scroll_y_f64()
        });
        view.scroll.offsets[index(side)] = applied;
    }
}

impl ContinuousDiff {
    pub fn reveal(&mut self, pos: &DiffLinePosition, cx: &mut Context<Self>) {
        let side = pos.side();
        if pos.path() != &self.path || pos.line() > self.rows[index(side)] {
            return;
        }
        let center = (pos.line() - 1) as f64 + 0.5;
        let mapped = self.document.opposite_row(side, center);
        let targets = SIDES.map(|s| if s == side { center } else { mapped });
        self.scroll.leader = side;
        self.scroll.offsets = SIDES.map(|s| self.editor(s).read(cx).scroll_y_f64());
        self.scroll.reveal = Some(targets);
        cx.notify();
    }
}

pub fn schedule_reveal(view: &ContinuousDiff, window: &mut Window, cx: &Context<ContinuousDiff>) {
    let Some(targets) = view.scroll.reveal else { return };
    cx.on_next_frame(window, move |view, _, cx| {
        if view.scroll.reveal != Some(targets) {
            return;
        }
        for side in SIDES {
            observe(view, side, cx);
            if view.scroll.reveal.is_none() {
                return;
            }
        }
        let mut unfolded = false;
        for side in SIDES {
            let i = index(side);
            let row = targets[i].floor() as usize;
            let editor = view.editor(side);
            let map = editor.read(cx).display_map();
            if row < view.rows[i]
                && row < map.buffer_line_count()
                && map.is_buffer_line_hidden(row)
                && let Ok(line) = u32::try_from(row)
            {
                unfolded |=
                    editor.update(cx, |state, cx| state.unfold_at(Position::new(line, 0), cx));
            }
        }
        if unfolded {
            cx.notify();
            return;
        }
        let offsets = SIDES.map(|side| {
            let i = index(side);
            let state = view.editor(side).read(cx);
            let viewport = Viewport::new(state)?;
            let row = display_at(state.display_map(), targets[i], view.rows[i]);
            Some((viewport, viewport.height / 2. - row * viewport.line_height))
        });
        if let [Some(left), Some(right)] = offsets {
            view.scroll.reveal = None;
            for (side, (viewport, y)) in SIDES.into_iter().zip([left, right]) {
                view.scroll.layouts[index(side)] = Some(viewport);
                set_offset(view, side, y, cx);
            }
        }
    });
}
