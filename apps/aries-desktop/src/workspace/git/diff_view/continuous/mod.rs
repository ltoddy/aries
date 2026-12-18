use std::sync::Arc;

use gpui_kit::component::diff::{
    DiffFile, DiffGutterMarker, DiffLinePosition, DiffLineRange, DiffSide,
};
use gpui_kit::component::input::EditorState;
use gpui_kit::{
    AnyElement, App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement,
    ParentElement, Render, SharedString, Styled, Subscription, Window, canvas, div, point, px,
    size,
};

use self::connector::{boundary_lines, connector};
use self::document::ContinuousDocument;
use self::interaction::SelectionState;
use self::pane::Pane;
use self::scroll::ScrollLink;

mod connector;
pub mod document;
mod interaction;
mod pane;
mod scroll;

const SIDES: [DiffSide; 2] = [DiffSide::Original, DiffSide::Modified];

fn index(side: DiffSide) -> usize {
    match side {
        DiffSide::Original => 0,
        DiffSide::Modified => 1,
    }
}

fn opposite(side: DiffSide) -> DiffSide {
    SIDES[1 - index(side)]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContinuousSelection {
    position: DiffLinePosition,
    lines: Option<DiffLineRange>,
}

impl ContinuousSelection {
    fn new(position: DiffLinePosition, lines: Option<DiffLineRange>) -> Self {
        Self { position, lines }
    }

    pub fn position(&self) -> &DiffLinePosition {
        &self.position
    }

    pub fn lines(&self) -> Option<&DiffLineRange> {
        self.lines.as_ref()
    }
}

pub struct ContinuousDiff {
    document: Arc<ContinuousDocument>,
    path: SharedString,
    panes: [Pane; 2],
    rows: [usize; 2],
    active: DiffSide,
    scroll: ScrollLink,
    selection: SelectionState,
    _observations: [Subscription; 2],
}

impl ContinuousDiff {
    pub fn new(
        document: Arc<ContinuousDocument>,
        file: &DiffFile,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let path = file.path().clone();
        let panes = SIDES.map(|side| {
            Pane::new(side, document.clone(), path.clone(), file.language(), window, cx)
        });
        let rows = SIDES.map(|side| document.row_count(side));
        let active = if rows[1] == 0 { DiffSide::Original } else { DiffSide::Modified };
        let observations = SIDES.map(|side| {
            cx.observe_in(panes[index(side)].editor(), window, move |this, _, window, cx| {
                interaction::observe(this, side, window, cx);
                scroll::observe(this, side, cx);
            })
        });
        Self {
            document,
            path,
            panes,
            rows,
            active,
            scroll: ScrollLink::new(active),
            selection: SelectionState::default(),
            _observations: observations,
        }
    }

    fn editor(&self, side: DiffSide) -> &Entity<EditorState> {
        self.panes[index(side)].editor()
    }

    pub fn gutter_controls(
        &self,
        markers: Vec<DiffGutterMarker>,
        render: impl Fn(&DiffGutterMarker) -> AnyElement + 'static,
    ) -> AnyElement {
        let (original, modified): (Vec<_>, Vec<_>) =
            markers.into_iter().partition(|marker| marker.position().side() == DiffSide::Original);
        let [left_editor, right_editor] = SIDES.map(|side| self.editor(side).clone());
        canvas(
            move |bounds, window, cx| {
                let left = left_editor.read(cx).input_bounds().right();
                let right = right_editor.read(cx).input_bounds().left();
                let width = (right - left) * 0.5;
                let mut controls = Vec::new();
                if width <= px(0.) {
                    return controls;
                }
                for (editor, markers, x) in
                    [(left_editor, original, left), (right_editor, modified, right - width)]
                {
                    let Some(visible) = editor.read(cx).visible_row_range() else { continue };
                    let first =
                        markers.partition_point(|marker| marker.position().line() <= visible.start);
                    for marker in
                        markers[first..].iter().take_while(|m| m.position().line() <= visible.end)
                    {
                        let Some(row) = editor.read(cx).row_bounds(marker.position().line() - 1)
                        else {
                            continue;
                        };
                        if row.bottom() <= bounds.top() || row.top() >= bounds.bottom() {
                            continue;
                        }
                        let mut control = render(marker);
                        control.prepaint_as_root(
                            point(x, row.top()),
                            size(width, row.size.height).into(),
                            window,
                            cx,
                        );
                        controls.push(control);
                    }
                }
                controls
            },
            |_, controls, window, cx| {
                for mut control in controls {
                    control.paint(window, cx);
                }
            },
        )
        .absolute()
        .inset_0()
        .into_any_element()
    }

    pub fn set_context(&self, context: Option<usize>, cx: &mut App) {
        for pane in &self.panes {
            pane.set_context(context, cx);
        }
    }

    pub fn highlight_matches(
        &self,
        positions: &[DiffLinePosition],
        active: Option<&DiffLinePosition>,
        cx: &mut App,
    ) {
        for pane in &self.panes {
            pane.highlight_matches(positions, active, cx);
        }
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.panes.iter().any(|pane| pane.editor().focus_handle(cx).is_focused(window))
    }
}

impl EventEmitter<Option<ContinuousSelection>> for ContinuousDiff {}

impl Focusable for ContinuousDiff {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.editor(self.active).focus_handle(cx)
    }
}

impl Render for ContinuousDiff {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        scroll::schedule_reveal(self, window, cx);
        let panel = |side| {
            let pane = &self.panes[index(side)];
            div()
                .relative()
                .flex_1()
                .h_full()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .child(pane.element(cx))
                .child(boundary_lines(self.document.clone(), side, pane.editor().clone()))
        };
        let body = div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_row()
            .items_stretch()
            .overflow_hidden()
            .child(panel(DiffSide::Original))
            .child(connector(
                self.document.clone(),
                self.panes[0].editor().clone(),
                self.panes[1].editor().clone(),
            ))
            .child(panel(DiffSide::Modified));
        interaction::bind(body, cx)
    }
}
