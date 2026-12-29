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
}

impl SubagentLink {
    pub fn new(started_at: Instant, calls: Vec<usize>) -> Self {
        Self {
            started_at,
            bubble_left: Cell::default(),
            source: Cell::default(),
            destinations: RefCell::new(calls.into_iter().map(|index| (index, index)).collect()),
            headers: RefCell::default(),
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
                let margin = px(2.).min(clip.size.height / 2.);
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

    pub fn overlay(self: Rc<Self>, list: ListState) -> impl IntoElement {
        canvas(
            |bounds, window, _| {
                visible_bounds(bounds, window).map(|bounds| {
                    let mut mask = window.content_mask();
                    mask.bounds = bounds;
                    mask
                })
            },
            move |_, mask, window, cx| {
                if let Some(mask) = mask {
                    window.with_content_mask(Some(mask), |window| self.paint(&list, window, cx));
                }
            },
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
        if viewport.size.height <= Pixels::ZERO {
            return;
        }
        let source = point(self.bubble_left.get() - px(2.), source.center().y);
        let scroll_top = list.logical_scroll_top();
        let headers = self.headers.take();
        let mut endpoints = BTreeMap::new();
        let margin = px(2.).min(viewport.size.height / 2.);
        let top = viewport.top() + margin;
        let bottom = viewport.bottom() - margin;
        let left = viewport.left() + px(2.);
        let right = (source.x - rems(1.75).to_pixels(window.rem_size())).max(left);
        for &(header, row) in self.destinations.borrow().iter() {
            let target = headers.get(&header).copied().unwrap_or_else(|| {
                let y = if row <= scroll_top.item_ix { top } else { bottom };
                point(right, y)
            });
            *endpoints
                .entry((target.x.clamp(left, right), target.y.clamp(top, bottom)))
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
        let mut path = PathBuilder::stroke(px(1.5));
        let targets = endpoints.iter().flat_map(|(&(x, y), &count)| {
            let spacing = px(8.).min((x - left) / (count - 1).max(1) as f32);
            (0..count).map(move |index| point(x - spacing * index as f32, y))
        });
        for target in targets.clone() {
            dash_curve(&mut path, source, target, phase);
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, color.opacity(0.85));
        }
        for endpoint in std::iter::once(source).chain(targets) {
            paint_endpoint(window, endpoint, color);
        }
        if animate {
            window.request_animation_frame();
        }
    }
}

fn paint_endpoint(window: &mut Window, endpoint: Point<Pixels>, color: Hsla) {
    window.paint_quad(
        fill(Bounds::new(endpoint - point(px(2.), px(2.)), size(px(4.), px(4.))), color)
            .corner_radii(px(2.)),
    );
}

fn dash_curve(path: &mut PathBuilder, source: Point<Pixels>, target: Point<Pixels>, phase: f32) {
    let gap = source.x - target.x;
    let bend = (gap * 0.55).max((source.y - target.y).abs() * 0.18).min(gap);
    let control_a = point(source.x - bend, source.y);
    let control_b = point(target.x + bend, target.y);
    let period = DASH_LENGTH + DASH_GAP;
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
