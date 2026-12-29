use std::time::Duration;

use gpui_kit::base::motion::{Presence, Transition};
use gpui_kit::component::text::TextViewMotion;

use crate::i18n::conversation as text;
use crate::workspace::conversation::attachment::image_preview_button;
use crate::workspace::conversation::model::display::compaction_parts;
use crate::workspace::conversation::timeline::*;

const STREAM_FADE_STAGGER: Duration = Duration::from_millis(10);

impl Timeline {
    pub fn sync_streaming_markdown(
        &mut self,
        index: usize,
        conversation: &Conversation,
        cx: &mut App,
    ) {
        let message = &conversation.messages()[index];
        let value = message.text();
        if !conversation.is_busy()
            || !conversation.is_streaming(index)
            || !matches!(message.role(), Role::Assistant | Role::Thought)
            || value.is_empty()
            || cx.reduce_motion()
        {
            return;
        }
        let tokens = cx.theme().motion_tokens();
        let motion = TextViewMotion::default()
            .with_stream_fade(tokens.duration_slow)
            .with_stream_fade_stagger(STREAM_FADE_STAGGER)
            .with_stream_fade_easing(tokens.easing_enter.clone());
        if let Some(state) = self.markdown.get(&index) {
            state.update(cx, |state, cx| {
                state.set_motion(motion);
                state.set_text(value, cx);
            });
        } else {
            let state = cx.new(|cx| {
                let mut state = TextViewState::markdown("", cx).motion(motion);
                state.push_str(value, cx);
                state
            });
            self.markdown.insert(index, state);
        }
    }

    fn markdown_state(
        &mut self,
        index: usize,
        text: impl AsRef<str>,
        cx: &mut Context<SessionView>,
    ) -> Entity<TextViewState> {
        let text = text.as_ref();
        let value = if text.is_empty() { text::empty_content() } else { text };
        let state = self
            .markdown
            .entry(index)
            .or_insert_with(|| cx.new(|cx| TextViewState::markdown(value, cx)))
            .clone();
        state.update(cx, |state, cx| state.set_text(value, cx));
        state
    }

    pub fn timeline_item(
        &mut self,
        index: usize,
        conversation: &Conversation,
        session_id: Option<&SessionId>,
        p: Palette,
        cx: &mut Context<SessionView>,
    ) -> AnyElement {
        self.images.cache_visible_images(index, &conversation.messages()[index]);
        let message = &conversation.messages()[index];
        let streaming = conversation.is_busy() && conversation.is_streaming(index);
        if message.role() == Role::Thought {
            let expanded = if conversation.is_streaming(index) {
                !self.collapsed_streaming_thoughts.contains(&index)
            } else {
                self.expanded_thoughts.contains(&index)
            };
            let id = ElementId::NamedChild(
                ElementId::NamedChild(
                    ElementId::from(("thought-motion", cx.entity_id())).into(),
                    match session_id {
                        Some(id) => format!("session:{id}").into(),
                        None => "no-session".into(),
                    },
                )
                .into(),
                index.to_string().into(),
            );
            let markdown = (expanded && (!streaming || !message.text().is_empty()))
                .then(|| self.markdown_state(index, message.text(), cx));
            return ThoughtMessage::from_message(
                index,
                p,
                message,
                id,
                expanded,
                markdown,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.with_timeline(|timeline, conversation, _| {
                        timeline.toggle_thought(index, conversation);
                    });
                    cx.notify();
                }),
            )
            .with_session(cx.weak_entity())
            .into_any_element();
        }
        if let Some(subagent) = message.subagent() {
            let collapsed = !self.expanded_subagents.contains(subagent.session_id());
            let id = subagent.session_id().clone();
            return SubagentMessage::from_subagent(
                subagent,
                p,
                collapsed,
                cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.with_timeline(|timeline, _, _| {
                        timeline.toggle_subagent(&id);
                        timeline.remeasure_message(index);
                    });
                    cx.notify();
                }),
            )
            .with_session(cx.weak_entity())
            .into_any_element();
        }
        if let Some(tool) = message.tool_call() {
            return ToolMessage::from_tool(
                index,
                tool,
                p,
                cx.entity_id(),
                session_id,
                self.tool_diffs.render(index, tool, p, cx.weak_entity()),
                cx.listener(move |this, _: &ClickEvent, window, cx| {
                    this.open_tool_details(index, window, cx);
                }),
            )
            .when_some(self.subagent_send(index), ToolMessage::with_subagent_send)
            .when_some(
                self.subagent_link.as_ref().filter(|link| link.includes_header(index)).cloned(),
                ToolMessage::with_subagent_link,
            )
            .into_any_element();
        }
        if message.role() == Role::User {
            let bubble =
                UserMessage::from_message(index, message, &self.images, p, cx.weak_entity());
            let flight = self.send_animation.as_ref().and_then(|motion| motion.sample(index, cx));
            return bubble
                .when(self.is_user_message_expanded(index), UserMessage::expanded)
                .when_some(flight, UserMessage::with_flight)
                .into_any_element();
        }
        let compaction = message.compaction();
        let (title, value, compaction_error) = if let Some(state) = compaction {
            let (summary, error) = compaction_parts(state);
            let value = match error.as_deref() {
                Some(error) if !summary.is_empty() => format!("{summary}\n\n{error}"),
                Some(error) => error.to_owned(),
                None => summary.clone(),
            };
            (summary, value, error)
        } else if message.role() == Role::Event
            && let Some(update) = message.updates().first()
        {
            let (title, body) = self
                .event_displays
                .entry(index)
                .or_insert_with(|| UpdateDisplay::from(&update.update).into_parts());
            (title.clone(), body.clone(), None)
        } else {
            (String::new(), message.text().to_owned(), None)
        };
        let body_text =
            if compaction.is_some() { compaction_error.as_deref() } else { Some(value.as_str()) };
        let assistant = message.role() == Role::Assistant;
        let markdown = body_text
            .filter(|body| !(assistant && streaming && body.is_empty()))
            .map(|body| self.markdown_state(index, body, cx));
        let indicator = markdown
            .as_ref()
            .filter(|_| assistant && !value.is_empty())
            .map(|state| StreamingIndicator::new(state.entity_id(), streaming));
        let compaction_status = compaction.map(|state| match state.status {
            CompactionStatus::InProgress => (text::in_progress(), IconName::LoaderCircle),
            CompactionStatus::Completed => (text::completed(), IconName::CircleCheck),
            CompactionStatus::Failed => (text::failed(), IconName::CircleX),
            CompactionStatus::Cancelled => (text::cancelled(), IconName::CirclePause),
            _ => (text::unknown_status(), IconName::CircleQuestionMark),
        });
        let card = message.role() == Role::Event && compaction.is_none();
        let body = div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .when(card, |body| body.px_2().py_1().rounded(cx.theme().radius).bg(p.bubble()))
            .when(card || !title.is_empty(), |body| {
                body.child(
                    div()
                        .id(("message-header", index))
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_color(p.muted())
                        .when(card, |header| {
                            header.child(Icon::new(IconName::Activity).size(rems(0.875)))
                        })
                        .when_some(
                            compaction.zip(compaction_status),
                            |header, (state, (_, icon))| {
                                let color = if state.status == CompactionStatus::Failed {
                                    p.danger()
                                } else {
                                    p.muted()
                                };
                                let summary = title.clone();
                                header
                                    .h_6()
                                    .when(!summary.is_empty(), |header| {
                                        header.tooltip(move |window, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(
                                                summary.clone(),
                                            )
                                            .build(window, cx)
                                        })
                                    })
                                    .child(MessageStatusIcon::new(
                                        ElementId::NamedChild(
                                            ElementId::NamedChild(
                                                ElementId::from((
                                                    "compaction-status-motion",
                                                    cx.entity_id(),
                                                ))
                                                .into(),
                                                match session_id {
                                                    Some(id) => format!("session:{id}").into(),
                                                    None => "no-session".into(),
                                                },
                                            )
                                            .into(),
                                            state.compaction_id.to_string().into(),
                                        ),
                                        state.status == CompactionStatus::InProgress,
                                        state.status == CompactionStatus::Completed,
                                        icon,
                                        color,
                                    ))
                                    .child(Icon::new(IconName::Activity).size(rems(0.875)))
                            },
                        )
                        .child(SelectableText::new(("message-title", index), title.clone())),
                )
            })
            .children(markdown.map(|markdown| {
                transcript_markdown(
                    TextView::new(&markdown),
                    format!("message:{index}"),
                    Some(cx.weak_entity()),
                    Some(p.muted()),
                )
            }))
            .children(message.updates().iter().enumerate().filter_map(
                |(attachment_index, update)| {
                    let content = match &update.update {
                        SessionUpdate::AgentMessageChunk(chunk)
                        | SessionUpdate::AgentThoughtChunk(chunk) => &chunk.content,
                        _ => return None,
                    };
                    resource_uri(content)?;
                    Some(
                        Attachment::from_content(index, attachment_index, content, None, p)
                            .with_session(cx.weak_entity())
                            .into_any_element(),
                    )
                },
            ))
            .when_some(self.images.images(index), |body, images| {
                body.child(div().id(("images", index)).w_full().flex().flex_col().gap_1().children(
                    images.iter().enumerate().map(|(image_index, image)| {
                        let name = if images.len() == 1 {
                            SharedString::from(text::image())
                        } else {
                            text::numbered_image(image_index + 1).into()
                        };
                        image_preview_button(
                            SharedString::from(format!(
                                "preview-image:{}:{image_index}",
                                image.id()
                            )),
                            name,
                            image.clone(),
                            img(image.clone())
                                .size_full()
                                .object_fit(ObjectFit::Contain)
                                .with_fallback(|| {
                                    div().child(text::image_preview_failed()).into_any_element()
                                }),
                        )
                        .w_full()
                        .h(rems(12.5))
                    }),
                ))
            });
        div()
            .id(("message", index))
            .aria_label(match compaction_status {
                Some((status, _)) => text::compaction_status(status),
                None => title,
            })
            .aria_value(value)
            .w_full()
            .flex()
            .when_some(indicator, |row, indicator| row.relative().child(indicator))
            .child(div().min_w_0().w_full().child(body))
            .into_any_element()
    }
}

#[derive(IntoElement)]
struct StreamingIndicator {
    message: EntityId,
    active: bool,
}

impl StreamingIndicator {
    fn new(message: EntityId, active: bool) -> Self {
        Self { message, active }
    }
}

impl RenderOnce for StreamingIndicator {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let tokens = cx.theme().motion_tokens();
        let presence =
            Presence::new(ElementId::from(("streaming-indicator", self.message)), self.active)
                .transition(
                    Transition::new(tokens.duration_normal).easing(tokens.easing_move.clone()),
                )
                .sample(window, cx);
        div().absolute().top(relative(1.)).left_0().when(presence.should_render(), |dot| {
            dot.size_1().rounded_full().bg(cx.theme().muted_foreground).opacity(presence.progress)
        })
    }
}
