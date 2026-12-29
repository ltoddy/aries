use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;

use agent_client_protocol::v1::schema::SessionId;
use aries_proto::{Subagent, SubagentStatus};
use gpui_kit::assets::IconName;
use gpui_kit::base::POPUP_PRIORITY;
use gpui_kit::component::bubble::{Bubble, BubbleVariant};
use gpui_kit::component::button::{Button, ButtonVariants as _};
use gpui_kit::component::clipboard::Clipboard;
use gpui_kit::component::hover_card::HoverCard;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::resizable::resize_handle;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::text::{TextView, TextViewStyle};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, Placement, Sizable, ThemeStyled, WindowExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use sha2::{Digest, Sha256};

use crate::i18n::session as text;
use crate::workspace::conversation::subagent_link::{self, SubagentLink};
use crate::workspace::session::session_view::SessionView;

const BUBBLE_PRIORITY: usize = POPUP_PRIORITY - 1;
const DEFAULT_LIST_MAX_HEIGHT: Rems = rems(16.);
const MIN_LIST_MAX_HEIGHT: Rems = rems(3.);

#[derive(Debug)]
pub struct SubagentBubble {
    hidden: bool,
    anchor: BubbleAnchor,
    list_max_height: Rems,
    visibility_focus: FocusHandle,
    resize_focus: FocusHandle,
    hovered: Option<HoveredAgent>,
}

#[derive(Debug)]
struct HoveredAgent {
    session: SessionId,
    agent: SharedString,
    started_at: Instant,
}

impl HoveredAgent {
    fn new(session: SessionId, agent: SharedString, started_at: Instant) -> Self {
        Self { session, agent, started_at }
    }
}

impl SubagentBubble {
    pub fn new(cx: &App) -> Self {
        Self {
            hidden: false,
            anchor: BubbleAnchor::center(2. / 5.),
            list_max_height: DEFAULT_LIST_MAX_HEIGHT,
            visibility_focus: cx.focus_handle(),
            resize_focus: cx.focus_handle(),
            hovered: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum BubbleAnchor {
    Center(f32),
    Top(f32),
}

impl BubbleAnchor {
    fn center(position: f32) -> Self {
        Self::Center(position)
    }

    fn top(position: f32) -> Self {
        Self::Top(position)
    }
}

#[derive(Clone, Copy)]
struct BubblePlacement {
    track: Bounds<Pixels>,
    bubble_size: Size<Pixels>,
    list_height: Pixels,
}

impl BubblePlacement {
    fn new(track: Bounds<Pixels>, bubble_size: Size<Pixels>) -> Self {
        Self { track, bubble_size, list_height: Pixels::ZERO }
    }

    fn origin(self, anchor: BubbleAnchor) -> Point<Pixels> {
        let top = match anchor {
            BubbleAnchor::Center(position) => {
                self.track.size.height * position - self.bubble_size.height / 2.
            },
            BubbleAnchor::Top(position) => self.track.size.height * position,
        };
        let travel = self.track.size.height - self.bubble_size.height;
        point(
            self.track.right() - self.bubble_size.width,
            self.track.origin.y + top.clamp(Pixels::ZERO, travel),
        )
    }

    fn center_y(self, anchor: BubbleAnchor) -> Pixels {
        self.origin(anchor).y + self.bubble_size.height / 2.
    }

    fn top_anchor(self, anchor: BubbleAnchor) -> BubbleAnchor {
        BubbleAnchor::top((self.origin(anchor).y - self.track.origin.y) / self.track.size.height)
    }

    fn list_height_limit(self) -> Pixels {
        (self.track.size.height - self.bubble_size.height + self.list_height).max(Pixels::ZERO)
    }

    fn position_for_center(self, y: Pixels) -> f32 {
        let half_height = self.bubble_size.height / 2.;
        let y = y - self.track.origin.y;
        let y = (y - half_height)
            .clamp(Pixels::ZERO, self.track.size.height - self.bubble_size.height)
            + half_height;
        y / self.track.size.height
    }
}

struct BubbleDrag {
    owner: EntityId,
    pointer_offset: Cell<Pixels>,
}

impl BubbleDrag {
    fn new(owner: EntityId) -> Self {
        Self { owner, pointer_offset: Cell::default() }
    }
}

#[derive(Clone, Copy)]
struct ResizeStart {
    pointer_y: Pixels,
    visible_height: Pixels,
    max_height: Pixels,
    anchor: BubbleAnchor,
}

impl ResizeStart {
    fn new(
        pointer_y: Pixels,
        placement: BubblePlacement,
        anchor: BubbleAnchor,
        max_height: Pixels,
    ) -> Self {
        Self {
            pointer_y,
            visible_height: placement.list_height,
            max_height: max_height.min(placement.list_height_limit()),
            anchor: placement.top_anchor(anchor),
        }
    }

    fn requested_height(self, pointer_y: Pixels) -> Pixels {
        let delta = pointer_y - self.pointer_y;
        let base = if delta < Pixels::ZERO { self.visible_height } else { self.max_height };
        base + delta
    }
}

struct BubbleResizeDrag {
    owner: EntityId,
    start: Cell<Option<ResizeStart>>,
}

impl BubbleResizeDrag {
    fn new(owner: EntityId) -> Self {
        Self { owner, start: Cell::new(None) }
    }
}

impl SessionView {
    pub fn subagent_link(&self) -> Option<Rc<SubagentLink>> {
        if self.subagent_bubble.hidden || self.execution.loading_id().is_some() {
            return None;
        }
        let hovered = self.subagent_bubble.hovered.as_ref()?;
        let session = self.execution.session_id().filter(|id| **id == hovered.session)?;
        let agent = self
            .execution
            .subagents()
            .iter()
            .find(|agent| agent.agent_id == hovered.agent.as_ref())?;
        let calls =
            subagent_link::tool_indices(self.execution.conversation(), session, &agent.agent_id);
        (!calls.is_empty()).then(|| Rc::new(SubagentLink::new(hovered.started_at, calls)))
    }

    fn hover_subagent(
        &mut self,
        session: &SessionId,
        agent: &SharedString,
        hovered: bool,
        cx: &mut Context<Self>,
    ) {
        if self.execution.session_id() != Some(session) || self.subagent_bubble.hidden {
            return;
        }
        let state = &mut self.subagent_bubble.hovered;
        let same =
            state.as_ref().is_some_and(|state| state.session == *session && state.agent == *agent);
        if hovered && !same {
            *state = Some(HoveredAgent::new(
                session.clone(),
                agent.clone(),
                cx.background_executor().now(),
            ));
            cx.notify();
        } else if !hovered && same {
            *state = None;
            cx.notify();
        }
    }

    pub fn render_subagents(
        &self,
        link: Option<Rc<SubagentLink>>,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let session_id = self.execution.session_id()?;
        let subagents = self.execution.subagents();
        let state = &self.subagent_bubble;
        let anchor = state.anchor;
        let hidden = state.hidden;
        let sends: Vec<_> =
            if hidden { Vec::new() } else { self.timeline.subagent_sends().collect() };
        if subagents.is_empty() && sends.is_empty() {
            return None;
        }
        let empty = subagents.is_empty();
        let incoming = empty.then(|| sends.clone());
        let placement = Rc::new(Cell::<Option<BubblePlacement>>::default());
        let visibility = self.render_subagent_visibility(cx);
        let shell = div().when(!empty, Div::occlude).popover_style(cx);
        let bubble = if state.hidden {
            shell.rounded(cx.theme().radius_full()).p_1().child(visibility)
        } else {
            let title = SharedString::from(text::subagent_list(subagents.len()));
            let measured_placement = placement.clone();
            shell
                .on_children_prepainted(move |children, window, cx| {
                    if let [header, rest @ ..] = children.as_slice() {
                        if let [list, _] = rest
                            && let Some(mut placement) = measured_placement.get()
                        {
                            placement.list_height = list.size.height;
                            measured_placement.set(Some(placement));
                        }
                        let target = point(
                            header.left()
                                + header.size.width.min(rems(3.).to_pixels(window.rem_size())) / 2.,
                            header.center().y,
                        );
                        let mask = window.content_mask();
                        for send in &sends {
                            send.draw(target, mask, BUBBLE_PRIORITY, window, cx);
                        }
                    }
                })
                .flex()
                .flex_col()
                .rounded(cx.theme().radius_2xl())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_shrink_0()
                        .gap_1()
                        .px_2()
                        .py_1()
                        .when(!empty, |header| header.border_b_1().border_color(cx.theme().border))
                        .child(Icon::new(IconName::Bot).small().flex_shrink_0())
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_ellipsis()
                                .child(title.clone()),
                        )
                        .when(!empty, |header| {
                            header
                                .child(self.render_subagent_refresh(cx))
                                .child(visibility)
                                .child(self.render_subagent_grip(&placement, cx))
                        }),
                )
                .when(!empty, |shell| {
                    shell
                        .child(
                            div()
                                .id("subagent-list")
                                .role(Role::List)
                                .aria_label(title)
                                .h_auto()
                                .min_h_0()
                                .max_h(state.list_max_height)
                                .overflow_y_scrollbar()
                                .child(div().flex().flex_col().p_1().children(
                                    subagents.iter().map(|agent| {
                                        let source = link
                                            .as_ref()
                                            .filter(|_| {
                                                state.hovered.as_ref().is_some_and(|row| {
                                                    row.agent.as_ref() == agent.agent_id
                                                })
                                            })
                                            .map(Rc::clone);
                                        render_entry(agent, session_id, source, cx)
                                    }),
                                )),
                        )
                        .child(self.render_subagent_resize(&placement, cx))
                })
        }
        .id(format!("session-subagents:{session_id}"));

        Some(
            canvas(
                move |bounds, window, cx| {
                    if incoming
                        .as_ref()
                        .is_some_and(|sends| !sends.iter().any(|send| send.has_source()))
                    {
                        return;
                    }
                    let mut mask = window.content_mask();
                    let visible = bounds.intersect(&mask.bounds);
                    mask.bounds = visible;
                    let rem = window.rem_size();
                    let track = visible.dilate(-rems(0.75).to_pixels(rem));
                    let min_width = if hidden { 2.5 } else { 6. };
                    let min_height = if hidden { 2.5 } else { 3. };
                    if track.size.width < rems(min_width).to_pixels(rem)
                        || track.size.height < rems(min_height).to_pixels(rem)
                    {
                        return;
                    }
                    let mut bubble = bubble
                        .when(!hidden, |bubble| bubble.w_80())
                        .max_h(track.size.height)
                        .max_w(track.size.width)
                        .into_any_element();
                    let bubble_size = bubble.layout_as_root(AvailableSpace::min_size(), window, cx);
                    if bubble_size.height > track.size.height
                        || bubble_size.width > track.size.width
                    {
                        return;
                    }
                    let resolved = BubblePlacement::new(track, bubble_size);
                    let origin = resolved.origin(anchor);
                    placement.set(Some(resolved));
                    if let Some(link) = link {
                        link.set_bubble_left(origin.x);
                    }
                    window.defer_draw(bubble, origin, BUBBLE_PRIORITY, Some(mask));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .into_any_element(),
        )
    }

    fn render_subagent_refresh(&self, cx: &Context<Self>) -> Button {
        let label = text::refresh_subagents();
        Button::new("subagent-refresh")
            .ghost()
            .xsmall()
            .icon(IconName::RefreshCw)
            .loading(self.execution.is_refreshing_subagents())
            .accessibility_label(label)
            .tooltip(label)
            .tooltip_placement(Placement::Left)
            .on_click(cx.listener(|this, _, window, cx| {
                this.execution.refresh_subagents_manually(window, cx);
            }))
    }

    fn render_subagent_visibility(&self, cx: &Context<Self>) -> Button {
        let state = &self.subagent_bubble;
        let (icon, label) = if state.hidden {
            (IconName::Eye, text::show_subagents())
        } else {
            (IconName::EyeOff, text::hide_subagents())
        };
        Button::new("subagent-visibility")
            .ghost()
            .xsmall()
            .when(state.hidden, |button| button.rounded(cx.theme().radius_full()))
            .icon(Icon::new(icon))
            .track_focus(&state.visibility_focus)
            .aria_expanded(!state.hidden)
            .accessibility_label(label)
            .tooltip(label)
            .tooltip_placement(Placement::Left)
            .on_click(cx.listener(|this, _, _, cx| {
                this.subagent_bubble.hidden = !this.subagent_bubble.hidden;
                this.subagent_bubble.hovered = None;
                this.timeline.cancel_subagent_sends();
                cx.notify();
            }))
    }

    fn render_subagent_grip(
        &self,
        placement: &Rc<Cell<Option<BubblePlacement>>>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let current = self.subagent_bubble.anchor;
        let drag_placement = placement.clone();
        let move_placement = placement.clone();
        let key_placement = placement.clone();
        let muted = cx.theme().muted;
        let ring = cx.theme().ring;
        div()
            .id("subagent-grip")
            .aria_label(text::move_subagents())
            .focusable()
            .tab_index(0)
            .flex()
            .items_center()
            .justify_center()
            .flex_shrink_0()
            .size_6()
            .rounded(cx.theme().radius)
            .cursor_ns_resize()
            .text_color(cx.theme().muted_foreground)
            .hover(|style| style.bg(muted))
            .focus_visible(|style| style.bg(muted).border_1().border_color(ring))
            .child(Icon::new(IconName::GripVertical).small())
            .tooltip(|window, cx| Tooltip::new(text::move_subagents()).build(window, cx))
            .on_drag(BubbleDrag::new(cx.entity_id()), move |drag, _, window, cx| {
                if let Some(placement) = drag_placement.get() {
                    drag.pointer_offset
                        .set(window.mouse_position().y - placement.center_y(current));
                }
                cx.new(|_| EmptyView)
            })
            .on_drag_move(cx.listener(move |this, event: &DragMoveEvent<BubbleDrag>, _, cx| {
                let drag = event.drag(cx);
                if drag.owner == cx.entity_id()
                    && let Some(placement) = move_placement.get()
                {
                    let center = event.event.position.y - drag.pointer_offset.get();
                    this.move_subagent_bubble(placement, center, cx);
                }
            }))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let direction = match event.keystroke.key.as_str() {
                    "up" => -1.,
                    "down" => 1.,
                    _ => return,
                };
                if event.keystroke.modifiers == Modifiers::none()
                    && let Some(placement) = key_placement.get()
                {
                    let y = placement.center_y(this.subagent_bubble.anchor)
                        + window.rem_size() * direction;
                    this.move_subagent_bubble(placement, y, cx);
                    cx.stop_propagation();
                }
            }))
    }

    fn move_subagent_bubble(
        &mut self,
        placement: BubblePlacement,
        center_y: Pixels,
        cx: &mut Context<Self>,
    ) {
        let anchor = BubbleAnchor::center(placement.position_for_center(center_y));
        if self.subagent_bubble.anchor != anchor {
            self.subagent_bubble.anchor = anchor;
            cx.notify();
        }
    }

    fn render_subagent_resize(
        &self,
        placement: &Rc<Cell<Option<BubblePlacement>>>,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let state = &self.subagent_bubble;
        let anchor = state.anchor;
        let max_height = state.list_max_height;
        let drag_placement = placement.clone();
        let move_placement = placement.clone();
        let key_placement = placement.clone();
        let label = text::resize_subagents();
        let ring = cx.theme().ring;
        let handle = resize_handle("subagent-resize", Axis::Vertical)
            .track_focus(&state.resize_focus)
            .tab_index(0)
            .role(Role::Splitter)
            .aria_orientation(accesskit::Orientation::Horizontal)
            .aria_label(label)
            .focus_visible(move |style| style.bg(ring))
            .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
            .on_drag(BubbleResizeDrag::new(cx.entity_id()), move |drag, _, window, cx| {
                if let Some(placement) = drag_placement.get() {
                    drag.start.set(Some(ResizeStart::new(
                        window.mouse_position().y,
                        placement,
                        anchor,
                        max_height.to_pixels(window.rem_size()),
                    )));
                }
                cx.new(|_| EmptyView)
            })
            .on_drag_move(cx.listener(
                move |this, event: &DragMoveEvent<BubbleResizeDrag>, window, cx| {
                    let drag = event.drag(cx);
                    if drag.owner == cx.entity_id()
                        && let Some(start) = drag.start.get()
                        && let Some(placement) = move_placement.get()
                    {
                        this.resize_subagent_list(
                            start.requested_height(event.event.position.y),
                            placement.list_height_limit(),
                            start.anchor,
                            window,
                            cx,
                        );
                    }
                },
            ))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers != Modifiers::none() {
                    return;
                }
                let Some(placement) = key_placement.get() else {
                    return;
                };
                let rem = window.rem_size();
                let limit = placement.list_height_limit();
                let height = match event.keystroke.key.as_str() {
                    "up" => placement.list_height - rem,
                    "down" => this.subagent_bubble.list_max_height.to_pixels(rem).min(limit) + rem,
                    _ => return,
                };
                this.resize_subagent_list(
                    height,
                    limit,
                    placement.top_anchor(this.subagent_bubble.anchor),
                    window,
                    cx,
                );
                cx.stop_propagation();
            }));
        div()
            .relative()
            .mx_2()
            .mb_1()
            .h_2()
            .flex_shrink_0()
            .child(div().absolute().bottom_0().left_0().w_full().child(handle))
    }

    fn resize_subagent_list(
        &mut self,
        requested: Pixels,
        limit: Pixels,
        anchor: BubbleAnchor,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let minimum = MIN_LIST_MAX_HEIGHT.to_pixels(window.rem_size()).min(limit);
        let height = Rems::from_pixels(requested.clamp(minimum, limit), window);
        if self.subagent_bubble.list_max_height != height {
            self.subagent_bubble.list_max_height = height;
            self.subagent_bubble.anchor = anchor;
            cx.notify();
        }
    }
}

fn render_entry(
    agent: &Subagent,
    session: &SessionId,
    link: Option<Rc<SubagentLink>>,
    cx: &Context<SessionView>,
) -> impl IntoElement {
    let name = agent.name.trim();
    let description = SharedString::from(agent.description.trim().to_owned());
    let id = SharedString::from(agent.agent_id.clone());
    let muted = cx.theme().muted;
    let hover_id = id.clone();
    let session = session.clone();
    div()
        .id(id.clone())
        .role(Role::ListItem)
        .relative()
        .flex()
        .items_center()
        .gap_2()
        .px_2()
        .py_1()
        .rounded(cx.theme().radius)
        .hover(|style| style.bg(muted))
        .on_hover(cx.listener(move |this, hovered, _, cx| {
            this.hover_subagent(&session, &hover_id, *hovered, cx);
        }))
        .when_some(link, |row, link| row.child(link.source()))
        .child(render_avatar(id.clone(), cx))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_sm()
                .whitespace_normal()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .child(render_status_icon(agent.status(), cx))
                        .when(!name.is_empty(), |heading| {
                            heading.child(
                                div()
                                    .min_w_0()
                                    .font_weight(FontWeight::MEDIUM)
                                    .truncate()
                                    .child(name.to_owned()),
                            )
                        })
                        .child(render_agent_id(id, cx)),
                )
                .when(!description.is_empty(), |entry| {
                    entry.child(
                        div()
                            .id("subagent-description")
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .truncate()
                            .child(description.clone())
                            .tooltip(move |window, cx| {
                                Tooltip::new(description.clone()).max_w(rems(24.)).build(window, cx)
                            }),
                    )
                }),
        )
}

fn render_status_icon(status: SubagentStatus, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (icon, color, label) = match status {
        SubagentStatus::InProgress => (IconName::LoaderCircle, theme.info, text::in_progress()),
        SubagentStatus::Completed => {
            (IconName::CircleCheck, theme.success, text::subagent_completed())
        },
        SubagentStatus::Failed => (IconName::CircleX, theme.danger, text::subagent_failed()),
        SubagentStatus::Unspecified => {
            (IconName::CircleQuestionMark, theme.muted_foreground, text::subagent_status_unknown())
        },
    };
    let icon = if status == SubagentStatus::InProgress {
        Spinner::new().icon(icon).small().color(color).ease(linear).into_any_element()
    } else {
        Icon::new(icon).small().text_color(color).into_any_element()
    };
    div()
        .id("subagent-status")
        .role(Role::Image)
        .aria_label(label)
        .flex_shrink_0()
        .child(icon)
        .tooltip(move |window, cx| Tooltip::new(label).build(window, cx))
}

fn render_agent_id(id: SharedString, cx: &App) -> impl IntoElement {
    let full_id = id.clone();
    div()
        .flex()
        .items_center()
        .min_w_0()
        .gap_1()
        .child(
            div()
                .id("subagent-id")
                .min_w_0()
                .truncate()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .font_family(cx.theme().mono_font_family.clone())
                .child(id.clone())
                .tooltip(move |window, cx| {
                    Tooltip::new(full_id.clone()).max_w(rems(24.)).build(window, cx)
                }),
        )
        .child(
            div().flex_shrink_0().child(
                Clipboard::new("copy-agent-id")
                    .accessibility_label(text::copy_subagent_id(&id))
                    .tooltip(text::copy_agent_id())
                    .value(id)
                    .on_copied(|_, window, cx| {
                        window.push_notification(
                            Notification::success(text::agent_id_copied())
                                .id1::<Notification>("subagent-id-copied"),
                            cx,
                        );
                    }),
            ),
        )
}

fn render_avatar(id: SharedString, cx: &Context<SessionView>) -> impl IntoElement {
    let view = cx.weak_entity();
    HoverCard::new("subagent-details")
        .appearance(false)
        .trigger_style(StyleRefinement::default().flex_shrink_0())
        .anchor(Anchor::RightCenter)
        .trigger(
            div()
                .id("subagent-avatar")
                .role(Role::Image)
                .aria_label(text::subagent_avatar())
                .flex()
                .items_center()
                .justify_center()
                .size_8()
                .child(identicon(&id, cx)),
        )
        .content(move |_, window, cx| {
            let view = view.upgrade();
            let agent = view.as_ref().and_then(|view| {
                view.read(cx)
                    .execution
                    .subagents()
                    .iter()
                    .find(|agent| agent.agent_id == id.as_ref())
            });
            let viewport = window.viewport_size();
            div()
                .id("subagent-details-content")
                .w(rems(40.))
                .max_w(viewport.width * 0.75)
                .max_h(rems(18.).to_pixels(window.rem_size()).min(viewport.height * 0.6))
                .overflow_y_scrollbar()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_stretch()
                        .gap_1()
                        .pr_2()
                        .child(render_detail(
                            "subagent-prompt-text",
                            text::subagent_last_prompt(),
                            agent.map(|agent| agent.last_prompt.as_str()),
                            text::subagent_no_prompt(),
                            cx,
                        ))
                        .child(Separator::horizontal().h_1())
                        .child(render_detail(
                            "subagent-output-text",
                            text::subagent_last_output(),
                            agent.and_then(|agent| agent.last_output.as_deref()),
                            text::subagent_no_output(),
                            cx,
                        )),
                )
        })
}

fn render_detail(
    id: &'static str,
    label: &'static str,
    value: Option<&str>,
    empty: &'static str,
    cx: &App,
) -> Bubble {
    Bubble::new().max_w_full().with_variant(BubbleVariant::Muted).child(
        div()
            .flex()
            .flex_col()
            .gap_1()
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).child(label))
            .child(div().min_w_0().whitespace_normal().map(|body| {
                match value.filter(|value| !value.trim().is_empty()) {
                    Some(value) => body.child(render_detail_markdown(id, value)),
                    None => body.text_color(cx.theme().muted_foreground).child(empty),
                }
            })),
    )
}

fn render_detail_markdown(id: &'static str, value: &str) -> TextView {
    let mut horizontal_scroll = StyleRefinement::default();
    horizontal_scroll.overflow.x = Some(Overflow::Scroll);
    TextView::markdown(id, value.to_owned())
        .style(
            TextViewStyle::default()
                .paragraph_gap(rems(0.5))
                .code_block(horizontal_scroll.clone().whitespace_nowrap())
                .table(horizontal_scroll),
        )
        .selectable(true)
        .scrollable(false)
        .w_full()
        .min_w_0()
        .link(|link, _| {
            let url = url::Url::parse(link.url.as_str()).ok()?;
            matches!(url.scheme(), "http" | "https" | "mailto").then(|| link.clone())
        })
}

fn identicon(agent_id: &str, cx: &App) -> impl IntoElement + use<> {
    const GRID_SIZE: usize = 5;
    const HALF_GRID: usize = GRID_SIZE.div_ceil(2);

    let digest = Sha256::digest(agent_id.as_bytes());
    let pattern = u16::from_le_bytes([digest[0], digest[1]]) | (1 << 7);
    let theme = cx.theme();
    let palette = [theme.chart_1, theme.chart_2, theme.chart_3, theme.chart_4, theme.chart_5];
    let color = palette[usize::from(digest[2]) % palette.len()];

    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let cell = bounds.size.width / GRID_SIZE as f32;
            let edge = |index| (cell * index as f32).round();
            for row in 0..GRID_SIZE {
                for column in 0..GRID_SIZE {
                    let mirrored = column.min(GRID_SIZE - 1 - column);
                    if pattern & (1 << (row * HALF_GRID + mirrored)) != 0 {
                        let top_left = bounds.origin + point(edge(column), edge(row));
                        let bottom_right = bounds.origin + point(edge(column + 1), edge(row + 1));
                        window
                            .paint_quad(fill(Bounds::from_corners(top_left, bottom_right), color));
                    }
                }
            }
        },
    )
    .size_5()
    .flex_shrink_0()
}
