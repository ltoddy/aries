use gpui_kit::IntoElement;
use gpui_kit::base::ScrollBounce;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{Sizable, v_flex};

use crate::copy::copy_button;
use crate::i18n::conversation as text;
use crate::workspace::conversation::chat_column;
use crate::workspace::conversation::timeline::turn_summary::TurnSummary;
use crate::workspace::conversation::timeline::turns::{Slot, TurnLayout};
use crate::workspace::conversation::timeline::*;
use crate::workspace::settings::ChatWidth;

const STEPS_PREVIEW_MAX_HEIGHT_REM: f32 = 32.;
const STEP_GAP_REM: f32 = 0.375;

impl Timeline {
    pub fn render_timeline(
        &mut self,
        conversation: &Conversation,
        loading_history: bool,
        subagent_link: Option<Rc<SubagentLink>>,
        width: ChatWidth,
        p: Palette,
        cx: &mut Context<SessionView>,
    ) -> AnyElement {
        self.subagent_link = subagent_link;
        self.prepare_subagent_sends(cx);
        let has_user_anchors =
            self.user_anchors.update(cx, |anchors, cx| anchors.sync(conversation, cx));
        if conversation.messages().is_empty() && conversation.error().is_none() {
            if loading_history {
                return render_loading_timeline(width, cx).into_any_element();
            }
            return EmptyTimeline { palette: p }.into_any_element();
        }
        let language = Language::current();
        if self.language != language {
            self.language = language;
            self.event_displays.clear();
            self.list.remeasure_items(0..self.list.item_count());
        }
        if self.send_animation.as_ref().is_some_and(|motion| motion.is_finished(cx))
            || !self.list.is_following_tail()
        {
            self.send_animation = None;
        }
        let layout = TurnLayout::new(conversation);
        let live_steps = layout.live_steps();
        let messages = conversation.messages().len();
        let busy = conversation.is_busy();
        let last = layout.last();
        if let Some(link) = &self.subagent_link {
            link.place_calls(|index| {
                if let Slot::Summary(turn) | Slot::Work(turn) = layout.slot(index)
                    && let Some(steps) = layout.span(turn).and_then(|span| span.steps())
                {
                    let header = if self.turn_expanded(turn, busy && last == Some(turn)) {
                        index
                    } else {
                        steps.start
                    };
                    return (header, steps.start);
                }
                (index, index)
            });
        }
        let pending_summary = (busy && live_steps.is_none()).then(|| {
            if conversation
                .messages()
                .last()
                .is_some_and(|message| message.role() == Role::Assistant)
            {
                messages - 1
            } else {
                messages
            }
        });
        self.sync_timeline_items(conversation, pending_summary);
        self.sync_live_steps(live_steps);
        let view = cx.weak_entity();
        let timeline = self.list.clone();
        div()
            .id("timeline")
            .flex_1()
            .min_h_0()
            .py_1()
            .relative()
            .child({
                let viewport = div().relative().size_full().child(
                    list(timeline, move |index, _, cx| {
                        view.update(cx, |this, cx| {
                            this.with_timeline(|timeline, conversation, session_id| {
                                let is_user = conversation
                                    .messages()
                                    .get(index)
                                    .is_some_and(|message| message.role() == Role::User);
                                let gap = if is_user { rems(2.) } else { rems(STEP_GAP_REM) };
                                let slot = layout.slot(index);
                                if matches!(slot, Slot::Work(_)) {
                                    return div().into_any_element();
                                }
                                let mut column = v_flex().gap_1();
                                if pending_summary == Some(index)
                                    && let Some(turn) = last
                                {
                                    column = column.child(TurnSummary::awaiting_steps(turn, p));
                                }
                                if let Slot::Summary(turn) = slot {
                                    let live = busy && last == Some(turn);
                                    let expanded = timeline.turn_expanded(turn, live);
                                    if let Some(span) = layout.span(turn)
                                        && let Some(steps) = span.steps()
                                    {
                                        let summary_link = timeline
                                            .subagent_link
                                            .as_ref()
                                            .filter(|link| !expanded && link.includes_header(index))
                                            .cloned();
                                        column = column.child(
                                            TurnSummary::new(
                                                turn,
                                                live,
                                                expanded,
                                                span.outcome(),
                                                p,
                                                cx.listener(move |this, _: &ClickEvent, _, cx| {
                                                    this.with_timeline(
                                                        |timeline, conversation, _| {
                                                            let live = conversation.is_busy()
                                                                && last == Some(turn);
                                                            timeline.toggle_turn(
                                                                turn,
                                                                live,
                                                                steps.clone(),
                                                            );
                                                        },
                                                    );
                                                    cx.notify();
                                                }),
                                            )
                                            .when_some(summary_link, |summary, link| {
                                                summary.with_subagent_link(link, index)
                                            }),
                                        );
                                        if expanded {
                                            column = column.child(timeline.render_steps(
                                                turn,
                                                &layout,
                                                conversation,
                                                session_id,
                                                p,
                                                cx,
                                            ));
                                        }
                                    }
                                } else if index < messages {
                                    column = column.child(timeline.timeline_item(
                                        index,
                                        conversation,
                                        session_id,
                                        p,
                                        cx,
                                    ));
                                    let reply = conversation.messages()[index].text();
                                    if slot == Slot::FinalReply && !reply.trim().is_empty() {
                                        let session = session_id
                                            .map_or_else(String::new, ToString::to_string);
                                        column = column.child(div().flex().child(copy_button(
                                            format!("copy-agent-reply:{session}:{index}"),
                                            reply,
                                            text::copy_agent_reply(),
                                        )));
                                    }
                                } else if pending_summary != Some(index) {
                                    column = column.child(
                                        div()
                                            .id("chat-error")
                                            .rounded(cx.theme().radius_lg)
                                            .p_3()
                                            .bg(p.bubble())
                                            .text_color(p.danger())
                                            .child(SelectableText::new(
                                                "chat-error-text",
                                                conversation.error().unwrap_or_default().to_owned(),
                                            )),
                                    );
                                }
                                div()
                                    .w_full()
                                    .when(is_user && index > 0, |row| row.pt_5())
                                    .pb(gap)
                                    .child(chat_column(width, column))
                                    .into_any_element()
                            })
                        })
                        .unwrap_or_else(|_| div().into_any_element())
                    })
                    .size_full()
                    .px_8(),
                );
                viewport.vertical_scrollbar(&self.list)
            })
            .when(has_user_anchors, |timeline| timeline.child(self.user_anchors.clone()))
            .when(!self.list.is_following_tail(), |el| {
                el.child(
                    div().absolute().bottom_4().left_0().right_0().flex().justify_center().child(
                        Button::new("scroll-to-bottom")
                            .ghost()
                            .icon(IconName::ArrowDown)
                            .size_8()
                            .rounded(cx.theme().radius_full())
                            .bg(p.input())
                            .text_color(p.muted())
                            .accessibility_label(text::latest_message())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.with_timeline(|timeline, _, _| {
                                    timeline.list().set_follow_mode(FollowMode::Tail);
                                });
                                cx.notify();
                            })),
                    ),
                )
            })
            .into_any_element()
    }

    fn render_steps(
        &mut self,
        turn: usize,
        layout: &TurnLayout,
        conversation: &Conversation,
        session_id: Option<&SessionId>,
        p: Palette,
        cx: &mut Context<SessionView>,
    ) -> impl IntoElement {
        let completed = self.completed_steps.get(&turn);
        let full = completed.is_some_and(|steps| steps.full);
        let overflowing = completed.is_some_and(|steps| steps.overflowing);
        let live = completed.is_none();
        let scroll =
            completed.map_or_else(|| self.live_scroll.clone(), |steps| steps.scroll.clone());
        if live && scroll.offset().y <= -scroll.max_offset().y {
            scroll.scroll_to_bottom();
        }

        let steps = layout.span(turn).and_then(|span| span.steps());
        let panel_link = steps.as_ref().and_then(|steps| {
            self.subagent_link.as_ref().and_then(|link| Rc::clone(link).steps_panel(steps.start))
        });
        let content = v_flex().w_full().flex_none().p_2().pr_4().gap(rems(STEP_GAP_REM)).children(
            steps
                .into_iter()
                .flatten()
                .filter(|&index| matches!(layout.slot(index), Slot::Summary(_) | Slot::Work(_)))
                .map(|index| self.timeline_item(index, conversation, session_id, p, cx)),
        );
        let panel = v_flex()
            .id(("turn-steps", turn))
            .relative()
            .w_full()
            .border_1()
            .border_color(p.border())
            .rounded(cx.theme().radius_lg)
            .children(panel_link)
            .when(full || overflowing, |panel| {
                panel.child(
                    div().flex().justify_end().px_2().pt_2().child(
                        Button::new(("turn-steps-mode", turn))
                            .ghost()
                            .small()
                            .aria_expanded(full)
                            .label(if full {
                                text::show_steps_preview()
                            } else {
                                text::expand_all_steps()
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.with_timeline(|timeline, _, _| {
                                    timeline.toggle_full_steps(turn)
                                });
                                cx.notify();
                            })),
                    ),
                )
            });
        if full {
            return panel.child(content);
        }

        let viewport = div()
            .id(("turn-steps-viewport", turn))
            .flex()
            .flex_col()
            .w_full()
            .max_h(rems(STEPS_PREVIEW_MAX_HEIGHT_REM))
            .overflow_y_scroll()
            .restrict_scroll_to_axis()
            .track_scroll(&scroll)
            .child(content);
        let view = cx.weak_entity();
        let viewport = div()
            .on_children_prepainted({
                let scroll = scroll.clone();
                move |_, _, cx| {
                    let has_overflow = scroll.max_offset().y > px(0.);
                    if !live && has_overflow != overflowing {
                        let view = view.clone();
                        cx.defer(move |cx| {
                            let _ = view.update(cx, |this, cx| {
                                if this.with_timeline(|timeline, _, _| {
                                    timeline.set_steps_overflowing(turn, has_overflow)
                                }) {
                                    cx.notify();
                                }
                            });
                        });
                    }
                }
            })
            .relative()
            .w_full()
            .child(ScrollBounce::new(("turn-steps-scroll", turn), &scroll, viewport).enabled(false))
            .vertical_scrollbar(&scroll);
        panel.child(viewport)
    }
}

fn render_loading_timeline(width: ChatWidth, cx: &App) -> impl IntoElement {
    let skeleton = || Skeleton::new().bg(cx.theme().border);
    let line = |id: &'static str, fraction| {
        div().id(id).w(relative(fraction)).child(skeleton().h_3().rounded(cx.theme().radius))
    };
    let turn = |id: &'static str, prompt_width, reply_width| {
        v_flex()
            .id(id)
            .gap_2()
            .child(
                div()
                    .id("prompt")
                    .self_end()
                    .w(relative(prompt_width))
                    .mb_6()
                    .child(skeleton().h_10().rounded(cx.theme().radius_lg)),
            )
            .child(line("reply-start", 0.8))
            .child(line("reply-end", reply_width))
    };
    v_flex()
        .id("timeline-loading")
        .role(gpui_kit::Role::Status)
        .aria_label(crate::i18n::session::loading())
        .flex_1()
        .min_h_0()
        .overflow_hidden()
        .justify_end()
        .px_8()
        .py_2()
        .child(
            chat_column(
                width,
                v_flex().gap_6().child(turn("previous-turn", 0.5, 0.6)).child(turn(
                    "latest-turn",
                    0.35,
                    0.45,
                )),
            )
            .flex_shrink_0(),
        )
}

#[derive(IntoElement)]
struct EmptyTimeline {
    palette: Palette,
}
impl RenderOnce for EmptyTimeline {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.palette;
        div().flex_1().min_h_0().px_6().flex().items_center().justify_center().child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_4()
                .max_w(rems(30.))
                .text_center()
                .child(
                    div()
                        .size(rems(3.5))
                        .rounded(cx.theme().radius_lg)
                        .bg(p.bubble())
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(IconName::Bot).size(rems(1.625))),
                )
                .child(
                    div()
                        .mt_1()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(text::start_conversation()),
                )
                .child(
                    div()
                        .text_sm()
                        .line_height(rems(1.5))
                        .text_color(p.muted())
                        .child(text::start_conversation_hint()),
                ),
        )
    }
}
