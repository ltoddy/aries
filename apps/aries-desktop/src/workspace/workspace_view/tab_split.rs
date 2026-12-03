use gpui_kit::base::ElementExt as _;

use crate::workspace::workspace_view::*;

const DROP_EDGE: f32 = 0.28;
const MIN_PANE_WIDTH: f32 = 10.;
const MIN_PANE_HEIGHT: f32 = 12.;

impl WorkspaceView {
    pub fn split_selected_tab(
        &mut self,
        side: SplitSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let group = self.tab_groups.active();
        if let Some(id) = group.selected() {
            self.split_tab(id, group.id(), side, window, cx);
        }
    }

    pub fn can_split_tab(&self, id: usize, target: TabGroupId, side: SplitSide, cx: &App) -> bool {
        self.tab_groups.can_split(id, target)
            && !self.terminal_zoomed
            && self.file_confirmation.is_none()
            && self.pending_file_operations.is_empty()
            && self.tab_groups.group(target).is_some_and(|group| {
                let size = group.bounds().size;
                let font_size = cx.theme().font_size;
                match side.axis() {
                    Axis::Horizontal => size.width >= font_size * (2. * MIN_PANE_WIDTH),
                    Axis::Vertical => size.height >= font_size * (2. * MIN_PANE_HEIGHT),
                }
            })
    }

    pub fn split_tab(
        &mut self,
        id: usize,
        target: TabGroupId,
        side: SplitSide,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.can_split_tab(id, target, side, cx)
            && self.begin_navigation(window, cx)
            && self.tab_groups.split(id, target, side, window, cx)
        {
            self.scroll_active_tab();
            self.sync_sidebar_active_session(cx);
            self.focus_active_tab(window, cx);
            cx.notify();
        }
    }

    pub fn render_tab_groups(
        &self,
        p: Palette,
        available: Size<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let root = self.tab_groups.root();
        let font = cx.theme().font_size;
        let minimum = size(
            (font * MIN_PANE_WIDTH).min(available.width / root.span(Axis::Horizontal)),
            (font * MIN_PANE_HEIGHT).min(available.height / root.span(Axis::Vertical)),
        );
        self.render_tab_node(root, p, minimum, &div().size_full().style().clone(), true, cx)
    }

    fn render_tab_node(
        &self,
        node: &TabNode,
        p: Palette,
        minimum: Size<Pixels>,
        style: &StyleRefinement,
        touches_title_bar: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match node {
            TabNode::Group(group) => self.render_tab_group(group, p, style, touches_title_bar, cx),
            TabNode::Split(split) => {
                let id = ("tab-split", split.id());
                let axis = split.axis();
                let (row, min_size) = match axis {
                    Axis::Horizontal => (h_resizable(id), minimum.width),
                    Axis::Vertical => (v_resizable(id), minimum.height),
                };
                row.with_state(split.state())
                    .children(
                        [
                            (split.first(), touches_title_bar),
                            (split.second(), touches_title_bar && axis == Axis::Horizontal),
                        ]
                        .map(|(node, touches_title_bar)| {
                            resizable_panel()
                                .size_range((min_size * node.span(axis))..Pixels::MAX)
                                .child(self.render_tab_node(
                                    node,
                                    p,
                                    minimum,
                                    style,
                                    touches_title_bar,
                                    cx,
                                ))
                        }),
                    )
                    .into_any_element()
            },
        }
    }

    fn render_tab_group(
        &self,
        group: &TabGroup,
        p: Palette,
        style: &StyleRefinement,
        touches_title_bar: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let target = group.id();
        let selected = group.selected().and_then(|id| self.tab_index(id)).map(|ix| &self.tabs[ix]);
        let bounds = group.bounds_handle();
        let active = target == self.tab_groups.active().id();
        let bar_color = if active { cx.theme().tab_bar } else { cx.theme().muted };
        div()
            .id(("tab-group", target.as_usize()))
            .track_focus(group.focus())
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .when(!touches_title_bar, |pane| {
                pane.child(
                    div()
                        .h_9()
                        .flex_shrink_0()
                        .px_2()
                        .bg(bar_color)
                        .border_b_1()
                        .border_color(cx.theme().border)
                        .child(self.render_tab_strip(group, p, cx)),
                )
            })
            .child(
                div()
                    .id(("tab-group-content", target.as_usize()))
                    .relative()
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .overflow_hidden()
                    .capture_any_mouse_down(cx.listener(
                        move |this, event: &MouseDownEvent, _, cx| {
                            if event.button == MouseButton::Left {
                                this.activate_group(target, cx);
                            }
                        },
                    ))
                    .on_prepaint(move |size, _, _| bounds.set(size))
                    .child(self.render_content(selected, p, style.clone(), cx))
                    .child(self.render_drop_targets(target, cx)),
            )
            .into_any_element()
    }

    fn render_drop_targets(&self, target: TabGroupId, cx: &mut Context<Self>) -> impl IntoElement {
        let preview = cx.theme().tokens.drop_target;
        let border = cx.theme().primary;
        let owner = cx.weak_entity();
        div()
            .absolute()
            .inset_0()
            .on_drop(cx.listener(move |this, drag: &DragTab, window, cx| {
                if drag.owner == cx.weak_entity()
                    && let Some(drop) = this.tab_drop(drag, target, window, cx)
                {
                    match drop {
                        TabDrop::Split(side) => this.split_tab(drag.id, target, side, window, cx),
                        TabDrop::Move => this.move_tab(drag, target, None, window, cx),
                    }
                }
            }))
            .children(
                [
                    TabDrop::split(SplitSide::left()),
                    TabDrop::split(SplitSide::right()),
                    TabDrop::split(SplitSide::top()),
                    TabDrop::split(SplitSide::bottom()),
                    TabDrop::join(),
                ]
                .map(|drop| {
                    let overlay = div().absolute();
                    let overlay = match drop {
                        TabDrop::Split(SplitSide::Left) => {
                            overlay.left_0().top_0().w(relative(0.5)).h_full()
                        },
                        TabDrop::Split(SplitSide::Right) => {
                            overlay.right_0().top_0().w(relative(0.5)).h_full()
                        },
                        TabDrop::Split(SplitSide::Top) => {
                            overlay.top_0().left_0().h(relative(0.5)).w_full()
                        },
                        TabDrop::Split(SplitSide::Bottom) => {
                            overlay.bottom_0().left_0().h(relative(0.5)).w_full()
                        },
                        TabDrop::Move => overlay.inset_0(),
                    };
                    let owner = owner.clone();
                    overlay.drag_over::<DragTab>(move |style, drag, window, cx| {
                        if drag.owner == owner
                            && owner.upgrade().is_some_and(|view| {
                                view.read(cx).tab_drop(drag, target, window, cx) == Some(drop)
                            })
                        {
                            style.bg(preview).border_1().border_color(border)
                        } else {
                            style
                        }
                    })
                }),
            )
    }

    fn tab_drop(
        &self,
        drag: &DragTab,
        target: TabGroupId,
        window: &Window,
        cx: &App,
    ) -> Option<TabDrop> {
        if self.file_confirmation.is_some() || !self.pending_file_operations.is_empty() {
            return None;
        }
        let source = self.tab_groups.containing(drag.id)?;
        let bounds = self.tab_groups.group(target)?.bounds();
        let position = window.mouse_position();
        if bounds.size.width <= Pixels::ZERO
            || bounds.size.height <= Pixels::ZERO
            || !bounds.contains(&position)
        {
            return None;
        }
        if let Some(side) = split_side_at(bounds, position)
            && self.can_split_tab(drag.id, target, side, cx)
        {
            return Some(TabDrop::split(side));
        }
        (source.id() != target).then_some(TabDrop::join())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TabDrop {
    Split(SplitSide),
    Move,
}

impl TabDrop {
    fn split(side: SplitSide) -> Self {
        Self::Split(side)
    }

    fn join() -> Self {
        Self::Move
    }
}

fn split_side_at(bounds: Bounds<Pixels>, position: Point<Pixels>) -> Option<SplitSide> {
    let x = (position.x - bounds.origin.x) / bounds.size.width;
    let y = (position.y - bounds.origin.y) / bounds.size.height;
    [
        (x, SplitSide::left()),
        (1. - x, SplitSide::right()),
        (y, SplitSide::top()),
        (1. - y, SplitSide::bottom()),
    ]
    .into_iter()
    .min_by(|(left, _), (right, _)| left.total_cmp(right))
    .and_then(|(distance, side)| (distance <= DROP_EDGE).then_some(side))
}
