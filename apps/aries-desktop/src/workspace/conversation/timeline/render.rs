use gpui_kit::IntoElement;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::separator::Separator;
use gpui_kit::component::skeleton::Skeleton;
use gpui_kit::component::{h_flex, v_flex};

use crate::i18n::conversation as text;
use crate::workspace::conversation::chat_column;
use crate::workspace::conversation::timeline::turn_summary::TurnSummary;
use crate::workspace::conversation::timeline::turns::{Slot, TurnLayout};
use crate::workspace::conversation::timeline::*;
use crate::workspace::settings::ChatWidth;

impl Timeline {
    pub fn render_timeline(
        &mut self,
        conversation: &Conversation,
        loading_history: bool,
        width: ChatWidth,
        p: Palette,
        cx: &mut Context<SessionView>,
    ) -> AnyElement {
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
        self.sync_timeline_items(conversation);
        let layout = TurnLayout::new(conversation);
        self.sync_live_turn(conversation, &layout);
        let messages = conversation.messages().len();
        let busy = conversation.is_busy();
        let last = layout.last();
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
                                let gap = if is_user { rems(2.) } else { rems(0.375) };
                                let slot = layout.slot(index);
                                let turn = match slot {
                                    Slot::Summary(turn) | Slot::Work(turn) => Some(turn),
                                    Slot::Plain => None,
                                };
                                let live = busy && turn.is_some_and(|turn| last == Some(turn));
                                let expanded =
                                    turn.is_none_or(|turn| timeline.turn_expanded(turn, live));
                                let usage = conversation.turn_usage(index);
                                if matches!(slot, Slot::Work(_)) && !expanded && usage.is_none() {
                                    return div().into_any_element();
                                }
                                let mut column = chat_column(width).flex().flex_col().gap_1();
                                if let Slot::Summary(turn) = slot
                                    && (!live || !expanded)
                                {
                                    let failures =
                                        layout.span(turn).map_or(0, |span| span.failures());
                                    let span = layout
                                        .span(turn)
                                        .map(|span| span.range())
                                        .unwrap_or(index..index);
                                    column = column.child(TurnSummary::new(
                                        turn,
                                        live,
                                        expanded,
                                        failures,
                                        p,
                                        cx.listener(move |this, _: &ClickEvent, _, cx| {
                                            this.with_timeline(|timeline, conversation, _| {
                                                let live =
                                                    conversation.is_busy() && last == Some(turn);
                                                timeline.toggle_turn(turn, live, span.clone());
                                            });
                                            cx.notify();
                                        }),
                                    ));
                                }
                                column = column.child(if index < messages && expanded {
                                    timeline.timeline_item(index, conversation, session_id, p, cx)
                                } else if index >= messages {
                                    div()
                                        .id("chat-error")
                                        .rounded(cx.theme().radius_lg)
                                        .p_3()
                                        .bg(p.bubble())
                                        .text_color(p.danger())
                                        .child(SelectableText::new(
                                            "chat-error-text",
                                            conversation.error().unwrap_or_default().to_owned(),
                                        ))
                                        .into_any_element()
                                } else {
                                    div().into_any_element()
                                });
                                if let Some(usage) = usage {
                                    let line = || Separator::horizontal().w(px(10.));
                                    column = column.child(
                                        h_flex()
                                            .justify_center()
                                            .gap_2()
                                            .py_1()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(line())
                                            .child(text::turn_tokens(
                                                usage.total_tokens,
                                                usage.input_tokens,
                                                usage.output_tokens,
                                            ))
                                            .child(line()),
                                    );
                                }
                                div()
                                    .w_full()
                                    .when(is_user && index > 0, |row| row.pt_5())
                                    .pb(gap)
                                    .child(column)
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
            chat_column(width)
                .flex_shrink_0()
                .flex()
                .flex_col()
                .gap_6()
                .child(turn("previous-turn", 0.5, 0.6))
                .child(turn("latest-turn", 0.35, 0.45)),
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
