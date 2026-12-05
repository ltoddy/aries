use crate::i18n::conversation as text;
use crate::workspace::conversation::model::display::compaction_parts;
use crate::workspace::conversation::timeline::*;

impl Timeline {
    fn markdown_state(
        &mut self,
        index: usize,
        text: &str,
        cx: &mut Context<SessionView>,
    ) -> Entity<TextViewState> {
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
            let markdown = expanded.then(|| self.markdown_state(index, message.text(), cx));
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
                    this.with_timeline(|timeline, _, _| timeline.toggle_subagent(&id));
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
            .into_any_element();
        }
        if message.role() == Role::User {
            return UserMessage::from_message(index, message, &self.images, p, cx.weak_entity())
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
        let markdown = body_text.map(|body| self.markdown_state(index, body, cx));
        let compaction_status = compaction.map(|state| match state.status {
            CompactionStatus::InProgress => (text::in_progress(), IconName::Loader),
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
                    images.iter().map(|image| {
                        img(image.clone())
                            .w_full()
                            .h(rems(12.5))
                            .object_fit(ObjectFit::Contain)
                            .with_fallback(|| {
                                div().child(text::image_preview_failed()).into_any_element()
                            })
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
            .child(div().min_w_0().w_full().child(body))
            .into_any_element()
    }
}
