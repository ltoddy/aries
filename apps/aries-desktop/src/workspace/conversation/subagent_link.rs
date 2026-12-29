use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;
use std::time::Instant;

use agent_client_protocol::v1::schema::{SessionId, ToolCall};
use gpui_kit::component::ActiveTheme;
use gpui_kit::*;
use serde_json::Value;

use crate::workspace::conversation::model::Conversation;

const DASH_LENGTH: f32 = 6.;
const DASH_GAP: f32 = 5.;
const FLOW_SPEED: f32 = 30.;
const CURVE_SAMPLES: usize = 64;
const ENDPOINT_RADIUS: Pixels = px(2.);

pub fn tool_indices(
    conversation: &Conversation,
    session: &SessionId,
    agent_id: &str,
) -> Vec<usize> {
    conversation
        .messages()
        .iter()
        .enumerate()
        .filter_map(|(index, message)| {
            let call = message.tool_call()?.call();
            (message.updates().first()?.session_id == *session && names_agent(call, agent_id))
                .then_some(index)
        })
        .collect()
}

fn names_agent(call: &ToolCall, agent_id: &str) -> bool {
    let matches = |value: &Value| value.get("agent_id").and_then(Value::as_str) == Some(agent_id);
    let input = call.raw_input.as_ref();
    let output = call.raw_output.as_ref();
    match call.name.as_deref() {
        Some("Agent") => input.is_some_and(matches) || output.is_some_and(matches),
        Some("Batch") => {
            let Some(calls) = input.and_then(|value| value.get("calls")).and_then(Value::as_array)
            else {
                return false;
            };
            let results = output
                .and_then(|value| value.get("results"))
                .and_then(Value::as_array)
                .filter(|results| results.len() == calls.len());
            calls.iter().enumerate().any(|(index, entry)| {
                entry.get("tool").and_then(Value::as_str) == Some("Agent")
                    && (entry.get("parameters").is_some_and(matches)
                        || results
                            .and_then(|results| results[index].get("result"))
                            .is_some_and(matches))
            })
        },
        _ => false,
    }
}

#[derive(Debug)]
pub struct SubagentLink {
    started_at: Instant,
    bubble_left: Cell<Pixels>,
    source: Cell<Option<Bounds<Pixels>>>,
    destinations: RefCell<Vec<(usize, usize)>>,
    headers: RefCell<HashMap<usize, Point<Pixels>>>,
    steps_panels: RefCell<HashMap<usize, Bounds<Pixels>>>,
}

impl SubagentLink {
    pub fn new(started_at: Instant, calls: Vec<usize>) -> Self {
        Self {
            started_at,
            bubble_left: Cell::default(),
            source: Cell::default(),
            destinations: RefCell::new(calls.into_iter().map(|index| (index, index)).collect()),
            headers: RefCell::default(),
            steps_panels: RefCell::default(),
        }
    }

    pub fn set_bubble_left(&self, left: Pixels) {
        self.bubble_left.set(left);
    }

    pub fn source(self: Rc<Self>) -> impl IntoElement {
        canvas(
            move |bounds, window, _| self.source.set(visible_bounds(bounds, window)),
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub fn place_calls(&self, mut place: impl FnMut(usize) -> (usize, usize)) {
        for destination in self.destinations.borrow_mut().iter_mut() {
            *destination = place(destination.0);
        }
    }

    pub fn includes_header(&self, index: usize) -> bool {
        self.destinations.borrow().binary_search_by_key(&index, |&(header, _)| header).is_ok()
    }

    pub fn target(self: Rc<Self>, index: usize) -> impl IntoElement {
        canvas(
            |bounds, window, _| {
                let clip = window.content_mask().bounds;
                let margin = ENDPOINT_RADIUS.min(clip.size.height / 2.);
                let y = if bounds.bottom() <= clip.top() {
                    clip.top() + margin
                } else if bounds.top() >= clip.bottom() {
                    clip.bottom() - margin
                } else {
                    bounds.intersect(&clip).center().y
                };
                point(bounds.right(), y)
            },
            move |_, target, _, _| {
                self.headers.borrow_mut().insert(index, target);
            },
        )
        .absolute()
        .inset_0()
    }

    pub fn steps_panel(self: Rc<Self>, row: usize) -> Option<impl IntoElement> {
        if !self.destinations.borrow().iter().any(|&(_, owner)| owner == row) {
            return None;
        }
        Some(
            canvas(
                |_, _, _| (),
                move |bounds, (), _, cx| {
                    let radius =
                        cx.theme().radius_lg.min(bounds.size.width.min(bounds.size.height) / 2.);
                    let corner_inset = radius * (1. - std::f32::consts::FRAC_1_SQRT_2);
                    self.steps_panels.borrow_mut().insert(row, bounds.inset(corner_inset));
                },
            )
            .absolute()
            .inset_0(),
        )
    }

    pub fn overlay(self: Rc<Self>, list: ListState) -> impl IntoElement {
        canvas(
            move |bounds, window, cx| {
                let Some(visible) = visible_bounds(bounds, window) else {
                    return;
                };
                let mut mask = window.content_mask();
                mask.bounds = visible;
                let mut overlay =
                    canvas(|_, _, _| (), move |_, (), window, cx| self.paint(&list, window, cx))
                        .w(visible.size.width)
                        .h(visible.size.height)
                        .into_any_element();
                overlay.layout_as_root(AvailableSpace::min_size(), window, cx);
                window.defer_draw(overlay, visible.origin, usize::MAX, Some(mask));
            },
            |_, (), _, _| {},
        )
        .absolute()
        .inset_0()
    }

    fn paint(&self, list: &ListState, window: &mut Window, cx: &App) {
        let Some(source) = self.source.get() else {
            return;
        };
        if !source.contains(&window.mouse_position()) || cx.has_active_drag() {
            return;
        }

        let viewport = list.viewport_bounds().intersect(&window.content_mask().bounds);
        if viewport.size.width <= Pixels::ZERO || viewport.size.height <= Pixels::ZERO {
            return;
        }
        let source = point(self.bubble_left.get() - ENDPOINT_RADIUS, source.center().y);
        let scroll_top = list.logical_scroll_top();
        let headers = self.headers.take();
        let panels = self.steps_panels.take();
        let mut endpoints = BTreeMap::new();
        let tool_right = source.x - rems(1.75).to_pixels(window.rem_size());
        for &(header, row) in self.destinations.borrow().iter() {
            let panel = panels.get(&row);
            let clip = panel.map(|bounds| viewport.intersect(bounds)).filter(|bounds| {
                bounds.size.width > Pixels::ZERO && bounds.size.height > Pixels::ZERO
            });
            let bounds = clip.unwrap_or(viewport);
            let inset = ENDPOINT_RADIUS.min(bounds.size.width.min(bounds.size.height) / 2.);
            let anchors = bounds.inset(inset);
            let right = tool_right.clamp(anchors.left(), anchors.right());
            let target = headers
                .get(&header)
                .filter(|_| panel.is_none() || clip.is_some())
                .copied()
                .unwrap_or_else(|| {
                    let above = panel.map_or(row <= scroll_top.item_ix, |bounds| {
                        bounds.bottom() <= viewport.top()
                    });
                    let y = if above { anchors.top() } else { anchors.bottom() };
                    point(right, y)
                });
            let (_, targets) =
                endpoints.entry(clip.map(|_| row)).or_insert_with(|| (bounds, BTreeMap::new()));
            *targets
                .entry((
                    target.x.clamp(anchors.left(), right),
                    target.y.clamp(anchors.top(), anchors.bottom()),
                ))
                .or_insert(0) += 1;
        }
        let animate = !cx.reduce_motion();
        let phase = if animate {
            cx.background_executor().now().saturating_duration_since(self.started_at).as_secs_f64()
                * f64::from(FLOW_SPEED)
        } else {
            0.
        };
        let period = DASH_LENGTH + DASH_GAP;
        let phase = phase.rem_euclid(f64::from(period)) as f32;
        let color = cx.theme().primary;
        let targets = endpoints.values().flat_map(|(bounds, endpoints)| {
            let left =
                bounds.left() + ENDPOINT_RADIUS.min(bounds.size.width.min(bounds.size.height) / 2.);
            endpoints.iter().flat_map(move |(&(x, y), &count)| {
                let spacing = px(8.).min((x - left) / (count - 1).max(1) as f32);
                (0..count).map(move |index| point(x - spacing * index as f32, y))
            })
        });
        let mut path = PathBuilder::stroke(px(1.5));
        for target in targets.clone() {
            dash_curve(&mut path, source, target, phase);
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color.opacity(0.85));
        }
        for target in targets {
            paint_endpoint(window, target, color);
        }
        paint_endpoint(window, source, color);
        if animate {
            window.request_animation_frame();
        }
    }
}

fn paint_endpoint(window: &mut Window, endpoint: Point<Pixels>, color: Hsla) {
    let radius = ENDPOINT_RADIUS;
    let diameter = radius * 2.;
    window.paint_quad(
        fill(Bounds::new(endpoint - point(radius, radius), size(diameter, diameter)), color)
            .corner_radii(radius),
    );
}

fn dash_curve(path: &mut PathBuilder, source: Point<Pixels>, target: Point<Pixels>, phase: f32) {
    let period = DASH_LENGTH + DASH_GAP;
    let delta = target - source;
    if f32::from(delta.x).hypot(f32::from(delta.y)) < period {
        path.move_to(source);
        path.line_to(target);
        return;
    }
    let gap = source.x - target.x;
    let distance_x = gap.abs();
    let bend = (distance_x * 0.55).max((source.y - target.y).abs() * 0.18).min(distance_x);
    let bend = if gap < Pixels::ZERO { -bend } else { bend };
    let control_a = point(source.x - bend, source.y);
    let control_b = point(target.x + bend, target.y);
    let mut next_dash = phase - period;
    let mut previous = source;
    let mut distance = 0.;
    for sample in 1..=CURVE_SAMPLES {
        let t = sample as f32 / CURVE_SAMPLES as f32;
        let u = 1. - t;
        let current = source * u.powi(3)
            + control_a * (3. * u * u * t)
            + control_b * (3. * u * t * t)
            + target * t.powi(3);
        let delta = current - previous;
        let length = f32::from(delta.x).hypot(f32::from(delta.y));
        let end = distance + length;
        if length > 0. {
            while next_dash < end {
                let dash_end = next_dash + DASH_LENGTH;
                if dash_end > distance {
                    if next_dash >= distance || sample == 1 {
                        path.move_to(previous + delta * ((next_dash - distance).max(0.) / length));
                    }
                    path.line_to(previous + delta * ((dash_end.min(end) - distance) / length));
                }
                if dash_end > end {
                    break;
                }
                next_dash += period;
            }
        }
        distance = end;
        previous = current;
    }
}

fn visible_bounds(bounds: Bounds<Pixels>, window: &Window) -> Option<Bounds<Pixels>> {
    let bounds = bounds.intersect(&window.content_mask().bounds);
    (bounds.size.width > Pixels::ZERO && bounds.size.height > Pixels::ZERO).then_some(bounds)
}
