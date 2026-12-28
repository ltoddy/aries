use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use agent_client_protocol::v1::schema::{ContentBlock, ToolCallContent};
use gpui_kit::assets::IconName;
use gpui_kit::base::motion::{Interpolate, Timing};
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::workspace::conversation::model::tool_call::ToolCallState;
use crate::workspace::conversation::timeline::Timeline;

const MAX_CONCURRENT_SENDS: usize = 3;
const PREVIEW_CHARACTERS: usize = 96;

#[derive(Debug)]
pub struct SubagentSend {
    index: usize,
    title: SharedString,
    preview: Option<SharedString>,
    queued_at: Instant,
    wait_for_target: Duration,
    timing: Timing,
    source: Cell<Option<Point<Pixels>>>,
    started_at: Cell<Option<Instant>>,
}

impl SubagentSend {
    fn new(index: usize, tool: &ToolCallState, cx: &App) -> Self {
        let motion = cx.theme().motion_tokens();
        let preview = tool.call().content.iter().find_map(|content| {
            if let ToolCallContent::Content(content) = content
                && let ContentBlock::Text(text) = &content.content
            {
                return text_preview(&text.text);
            }
            None
        });
        Self {
            index,
            title: text_preview(tool.title()).unwrap_or_else(|| tool.title().into()),
            preview,
            queued_at: cx.background_executor().now(),
            wait_for_target: motion.duration_slow * 2,
            timing: Timing::new(motion.duration_slow + motion.duration_normal)
                .ease(motion.easing_exit.clone()),
            source: Cell::new(None),
            started_at: Cell::new(None),
        }
    }

    fn is_finished(&self, cx: &App) -> bool {
        let now = cx.background_executor().now();
        cx.reduce_motion()
            || match self.started_at.get() {
                Some(start) => self.timing.sample(now.saturating_duration_since(start)).finished,
                None => now.saturating_duration_since(self.queued_at) >= self.wait_for_target,
            }
    }

    pub fn has_source(&self) -> bool {
        self.source.get().is_some()
    }

    pub fn capture_source(&self, bounds: Bounds<Pixels>, window: &Window) {
        if self.started_at.get().is_some() {
            return;
        }
        let visible = bounds.intersect(&window.content_mask().bounds);
        if visible.size.width > Pixels::ZERO && visible.size.height > Pixels::ZERO {
            self.source.set(Some(point(visible.left(), visible.center().y)));
        }
    }

    pub fn draw(
        &self,
        target: Point<Pixels>,
        mask: ContentMask<Pixels>,
        priority: usize,
        window: &mut Window,
        cx: &mut App,
    ) {
        let Some(source) = self.source.get().filter(|source| mask.bounds.contains(source)) else {
            return;
        };
        if self.is_finished(cx) {
            return;
        }
        let now = cx.background_executor().now();
        let start = self.started_at.get().unwrap_or_else(|| {
            self.started_at.set(Some(now));
            now
        });
        let progress = self.timing.sample(now.saturating_duration_since(start)).directed_progress;
        let rem = window.rem_size();
        let width = rems(19.).to_pixels(rem).min(mask.bounds.size.width * 0.65);
        let height = rems(if self.preview.is_some() { 2.5 } else { 1.625 }).to_pixels(rem);
        let available = mask.bounds;
        let start = Bounds::new(
            point(
                source.x.clamp(available.left(), available.right() - width),
                (source.y - height / 2.)
                    .clamp(available.top(), (available.bottom() - height).max(available.top())),
            ),
            size(width, height),
        );
        let fold = SendFold::new(start, target, rems(1.75).to_pixels(rem), progress);
        let opacity = 1. - ((progress - 0.78) / 0.22).clamp(0., 1.);
        let text_opacity = 1. - ((progress - 0.12) / 0.4).clamp(0., 1.);
        let theme = cx.theme();
        let radius = theme.radius_lg;
        let background = theme.popover.opacity(opacity);
        let border = theme.border.opacity(opacity);
        let mut overlay = div()
            .relative()
            .w(available.size.width)
            .h(available.size.height)
            .child(
                canvas(
                    |_, _, _| (),
                    move |_, (), window, _| {
                        if let Some(path) = fold.outline(PathBuilder::fill(), radius) {
                            window.paint_path(path, background);
                        }
                        if let Some(path) = fold.outline(PathBuilder::stroke(px(1.)), radius) {
                            window.paint_path(path, border);
                        }
                    },
                )
                .absolute()
                .inset_0(),
            )
            .when(text_opacity > 0., |overlay| {
                overlay.child(self.label(fold.label_bounds(), available, text_opacity, cx))
            })
            .into_any_element();
        overlay.layout_as_root(AvailableSpace::min_size(), window, cx);
        window.defer_draw(overlay, available.origin, priority, Some(mask));
        window.request_animation_frame();
    }

    fn label(
        &self,
        bounds: Bounds<Pixels>,
        available: Bounds<Pixels>,
        opacity: f32,
        cx: &App,
    ) -> Div {
        let theme = cx.theme();
        div()
            .absolute()
            .left(bounds.left() - available.left())
            .top(bounds.top() - available.top())
            .w(bounds.size.width)
            .h(bounds.size.height)
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .overflow_hidden()
            .text_color(theme.popover_foreground)
            .text_xs()
            .opacity(opacity)
            .child(Icon::new(IconName::Send).size(rems(0.875)).flex_shrink_0())
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(Text::new_inaccessible(self.title.clone())),
                    )
                    .children(self.preview.iter().map(|preview| {
                        div()
                            .truncate()
                            .text_color(theme.muted_foreground)
                            .child(Text::new_inaccessible(preview.clone()))
                    })),
            )
    }
}

#[derive(Clone, Copy)]
struct SendFold {
    rear: Point<Pixels>,
    tip: Point<Pixels>,
    rear_half_height: Pixels,
    tip_half_height: Pixels,
    body_width: Pixels,
    direction: f32,
}

impl SendFold {
    fn new(start: Bounds<Pixels>, target: Point<Pixels>, lift: Pixels, progress: f32) -> Self {
        let (rear_x, tip_x, direction) = if target.x >= start.center().x {
            (start.left(), start.right(), 1.)
        } else {
            (start.right(), start.left(), -1.)
        };
        let travel = |x: Pixels, t: f32| {
            point(
                x.interpolate(&target.x, t),
                start.center().y.interpolate(&target.y, t) - lift * (4. * t * (1. - t)),
            )
        };
        let rear_progress = progress.powi(2);
        let tip_progress = 1. - (1. - progress).powi(3);
        let half_height = start.size.height / 2.;
        let rear = travel(rear_x, rear_progress);
        let tip = travel(tip_x, tip_progress);
        let span = ((tip.x - rear.x) * direction).max(Pixels::ZERO);
        Self {
            rear,
            tip,
            rear_half_height: half_height * (1. - rear_progress),
            tip_half_height: half_height * (1. - tip_progress),
            body_width: span.min(start.size.width) * (1. - progress).powi(2),
            direction,
        }
    }

    fn outline(self, mut path: PathBuilder, radius: Pixels) -> Option<Path> {
        let span = (self.tip.x - self.rear.x) * self.direction;
        if span <= Pixels::ZERO {
            return None;
        }
        let rear_radius = radius.min(self.rear_half_height).min(span / 4.);
        let tip_radius = radius.min(self.tip_half_height).min(span / 4.);
        let rear = point(self.rear.x + rear_radius * self.direction, self.rear.y);
        let tip = point(self.tip.x - tip_radius * self.direction, self.tip.y);
        let rear_top = rear.y - self.rear_half_height;
        let tip_top = tip.y - self.tip_half_height;
        let rear_bottom = rear.y + self.rear_half_height;
        let tip_bottom = tip.y + self.tip_half_height;
        let body_end = self.rear.x + self.body_width.min(span - tip_radius) * self.direction;
        let body_end =
            if self.direction > 0. { body_end.max(rear.x) } else { body_end.min(rear.x) };
        let midpoint = body_end.interpolate(&tip.x, 0.5);
        path.move_to(point(rear.x, rear_top));
        path.line_to(point(body_end, rear_top));
        path.cubic_bezier_to(
            point(tip.x, tip_top),
            point(midpoint, rear_top),
            point(midpoint, tip_top),
        );
        path.curve_to(point(self.tip.x, tip_top + tip_radius), point(self.tip.x, tip_top));
        path.line_to(point(self.tip.x, tip_bottom - tip_radius));
        path.curve_to(point(tip.x, tip_bottom), point(self.tip.x, tip_bottom));
        path.cubic_bezier_to(
            point(body_end, rear_bottom),
            point(midpoint, tip_bottom),
            point(midpoint, rear_bottom),
        );
        path.line_to(point(rear.x, rear_bottom));
        path.curve_to(
            point(self.rear.x, rear_bottom - rear_radius),
            point(self.rear.x, rear_bottom),
        );
        path.line_to(point(self.rear.x, rear_top + rear_radius));
        path.curve_to(point(rear.x, rear_top), point(self.rear.x, rear_top));
        path.close();
        path.build().ok()
    }

    fn label_bounds(self) -> Bounds<Pixels> {
        let x = if self.direction > 0. { self.rear.x } else { self.rear.x - self.body_width };
        Bounds::new(
            point(x, self.rear.y - self.rear_half_height),
            size(self.body_width, self.rear_half_height * 2.),
        )
    }
}

impl Timeline {
    pub fn animate_subagent_send(&mut self, index: usize, tool: &ToolCallState, cx: &App) {
        self.prune_subagent_sends(cx);
        if !cx.reduce_motion() {
            if self.subagent_sends.len() == MAX_CONCURRENT_SENDS {
                self.subagent_sends.pop_front();
            }
            self.subagent_sends.push_back(Rc::new(SubagentSend::new(index, tool, cx)));
        }
    }

    pub fn subagent_sends(&self) -> impl Iterator<Item = Rc<SubagentSend>> + '_ {
        self.subagent_sends.iter().cloned()
    }

    pub fn cancel_subagent_sends(&mut self) {
        self.subagent_sends.clear();
    }

    fn prune_subagent_sends(&mut self, cx: &App) {
        self.subagent_sends.retain(|send| !send.is_finished(cx));
    }

    pub fn prepare_subagent_sends(&mut self, cx: &App) {
        self.prune_subagent_sends(cx);
        for send in &self.subagent_sends {
            if send.started_at.get().is_none() {
                send.source.set(None);
            }
        }
    }

    pub fn subagent_send(&self, index: usize) -> Option<Rc<SubagentSend>> {
        self.subagent_sends.iter().find(|send| send.index == index).cloned()
    }
}

fn text_preview(text: &str) -> Option<SharedString> {
    let mut lines = text.trim().lines();
    let mut characters = lines.next()?.trim().chars();
    let mut preview: String = characters.by_ref().take(PREVIEW_CHARACTERS).collect();
    if characters.next().is_some() || lines.next().is_some() {
        preview.push('…');
    }
    Some(preview.into())
}
