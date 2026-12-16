use std::collections::{HashMap, HashSet};

use agent_client_protocol::schema::MaybeUndefined;
use agent_client_protocol::v1::schema::{
    AvailableCommand, CompactionStatus, CompactionUpdate, ContentBlock, ContentChunk, CursorAnchor,
    CursorAnchorPosition, CursorCapabilities, CursorId, MessageId, PlanEntry, SessionConfigOption,
    SessionId, SessionNotification, SessionUpdate, ToolCall, ToolCallId,
};

use crate::i18n::conversation as text;
use crate::workspace::conversation::model::subagent::SubagentState;
use crate::workspace::conversation::model::tool_call::ToolCallState;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    Thought,
    Event,
}

#[derive(Clone, Debug)]
pub struct Message {
    role: Role,
    text: String,
    updates: Vec<SessionNotification>,
    compaction: Option<CompactionUpdate>,
    tool_call: Option<ToolCallState>,
    subagent: Option<SubagentState>,
}

impl Message {
    fn user(session_id: &SessionId, content: &[ContentBlock]) -> Self {
        let text = content
            .iter()
            .filter_map(|block| match block {
                ContentBlock::Text(text) => Some(text.text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n\n");
        let updates = content
            .iter()
            .cloned()
            .map(|block| {
                SessionNotification::new(
                    session_id.clone(),
                    SessionUpdate::UserMessageChunk(ContentChunk::new(block)),
                )
            })
            .collect();
        Self { role: Role::User, text, updates, compaction: None, tool_call: None, subagent: None }
    }
    fn user_id(&self) -> Option<&MessageId> {
        user_chunk(self.updates.last()?)?.message_id.as_ref()
    }
    pub fn tool_call(&self) -> Option<&ToolCallState> {
        self.tool_call.as_ref()
    }
    pub fn role(&self) -> Role {
        self.role
    }
    pub fn text(&self) -> &str {
        &self.text
    }
    pub fn updates(&self) -> &[SessionNotification] {
        &self.updates
    }
    pub fn attachments(&self) -> impl Iterator<Item = (usize, &ContentBlock)> {
        self.updates.iter().enumerate().filter_map(|(index, notification)| {
            match &notification.update {
                SessionUpdate::UserMessageChunk(chunk)
                    if !matches!(chunk.content, ContentBlock::Text(_)) =>
                {
                    Some((index, &chunk.content))
                },
                _ => None,
            }
        })
    }
    pub fn compaction(&self) -> Option<&CompactionUpdate> {
        self.compaction.as_ref()
    }
    pub fn subagent(&self) -> Option<&SubagentState> {
        self.subagent.as_ref()
    }
}

#[derive(Debug)]
struct SubagentMessageRoute {
    first_seen_at: usize,
    sender: Option<SessionId>,
    recipient: Option<SessionId>,
    pending: Vec<String>,
}

impl SubagentMessageRoute {
    fn new(first_seen_at: usize) -> Self {
        Self { first_seen_at, sender: None, recipient: None, pending: Vec::new() }
    }

    fn route(&self, parent: &SessionId) -> Option<&SessionId> {
        self.sender
            .as_ref()
            .filter(|id| *id != parent)
            .or_else(|| self.recipient.as_ref().filter(|id| *id != parent))
    }
}

#[derive(Debug, Default)]
struct SessionCursor {
    anchor: Option<CursorAnchor>,
    capabilities: Option<CursorCapabilities>,
}

impl SessionCursor {
    fn before_user(&self) -> Option<&MessageId> {
        let CursorAnchor::UserMessage(anchor) = self.anchor.as_ref()? else { return None };
        (anchor.position == CursorAnchorPosition::Before).then_some(&anchor.message_id)
    }
}

#[derive(Debug)]
struct UserRow {
    index: usize,
    confirmed: bool,
}

impl UserRow {
    fn new(index: usize) -> Self {
        Self { index, confirmed: false }
    }
}

#[derive(Debug, Default)]
pub struct Conversation {
    messages: Vec<Message>,
    local_prompt: Option<usize>,
    error: Option<String>,
    session_title: Option<String>,
    available_commands: Vec<AvailableCommand>,
    config_options: Vec<SessionConfigOption>,
    plan: Vec<PlanEntry>,
    stream: Option<usize>,
    echo_block: Option<usize>,
    user_rows: HashMap<MessageId, UserRow>,
    cursors: HashMap<CursorId, SessionCursor>,
    tools: HashMap<(SessionId, ToolCallId), usize>,
    subagents: HashMap<SessionId, usize>,
    subagent_message_route: HashMap<(SessionId, MessageId), SubagentMessageRoute>,
}

impl Conversation {
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }
    pub fn is_busy(&self) -> bool {
        self.local_prompt.is_some()
    }
    pub fn is_streaming(&self, index: usize) -> bool {
        self.stream == Some(index)
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn available_commands(&self) -> &[AvailableCommand] {
        &self.available_commands
    }

    pub fn plan(&self) -> &[PlanEntry] {
        &self.plan
    }

    pub fn clear_plan(&mut self) {
        self.plan.clear();
    }

    pub fn config_options(&self) -> &[SessionConfigOption] {
        &self.config_options
    }

    pub fn set_config_options(&mut self, options: Vec<SessionConfigOption>) {
        self.config_options = options;
    }

    pub fn begin_turn(&mut self, session_id: &SessionId, content: &[ContentBlock]) -> bool {
        if self.is_busy() || content.is_empty() {
            return false;
        }
        self.end_segment();
        self.local_prompt = Some(self.messages.len());
        self.messages.push(Message::user(session_id, content));
        self.echo_block = Some(0);
        self.error = None;
        true
    }

    fn record_user_row(&mut self, id: &MessageId, index: usize, confirmed: bool) {
        let row = self.user_rows.entry(id.clone()).or_insert_with(|| UserRow::new(index));
        row.confirmed = row.index == index && confirmed;
    }

    fn user_row(&self, id: &MessageId) -> Option<usize> {
        self.user_rows.get(id).filter(|row| row.confirmed).map(|row| row.index)
    }

    pub fn rewind_cursor(&self, index: usize) -> Option<&CursorId> {
        let id = self.messages.get(index)?.user_id()?;
        if self.user_row(id) != Some(index) {
            return None;
        }
        self.cursors.iter().find_map(|(cursor, state)| {
            (state.before_user() == Some(id)
                && state.capabilities.as_ref().is_some_and(|caps| caps.rewind.is_some()))
            .then_some(cursor)
        })
    }

    pub fn rewind_to(&mut self, cursor: &CursorId) -> bool {
        let Some(index) = self
            .cursors
            .get(cursor)
            .and_then(SessionCursor::before_user)
            .and_then(|id| self.user_row(id))
        else {
            return false;
        };
        self.messages.truncate(index);
        self.user_rows.retain(|_, row| row.index < index);
        self.cursors.retain(|_, state| {
            state
                .before_user()
                .and_then(|id| self.user_rows.get(id))
                .is_some_and(|row| row.confirmed)
        });
        self.tools.retain(|_, row| *row < index);
        self.subagents.retain(|_, row| *row < index);
        let mut removed = HashSet::new();
        self.subagent_message_route.retain(|(parent, id), route| {
            if route.first_seen_at > index {
                removed.insert(id.clone());
                return false;
            }
            route.route(parent).is_some_and(|child| self.subagents.contains_key(child))
        });
        if !removed.is_empty() {
            for child in self.messages.iter_mut().filter_map(|message| message.subagent.as_mut()) {
                child.remove_messages(&removed);
            }
        }
        self.end_segment();
        self.plan.clear();
        self.local_prompt = None;
        self.error = None;
        true
    }

    fn match_user_echo(&mut self, notification: &SessionNotification) -> Option<(usize, usize)> {
        let block = self.echo_block.take()?;
        let chunk = user_chunk(notification)?;
        let index = self.local_prompt?;
        let updates = &self.messages[index].updates;
        let expected = updates.get(block)?;
        if expected.session_id != notification.session_id
            || user_chunk(expected)?.content != chunk.content
            || (block > 0 && user_chunk(&updates[0])?.message_id != chunk.message_id)
        {
            return None;
        }
        self.echo_block = (block + 1 < updates.len()).then_some(block + 1);
        if let Some(id) = &chunk.message_id {
            self.record_user_row(id, index, self.echo_block.is_none());
        }
        Some((index, block))
    }

    pub fn format_history_user_messages(&mut self) {
        for message in &mut self.messages {
            if message.role != Role::User {
                continue;
            }
            message.text = message
                .updates
                .iter()
                .filter_map(|notification| match &notification.update {
                    SessionUpdate::UserMessageChunk(chunk) => match &chunk.content {
                        ContentBlock::Text(text) => Some(text.text.as_str()),
                        _ => None,
                    },
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n\n");
        }
    }

    pub fn receive(&mut self, notification: SessionNotification) -> Option<usize> {
        match notification.update {
            SessionUpdate::CursorUpdate(update) => {
                let cursor = self.cursors.entry(update.cursor_id).or_default();
                if cursor.anchor.is_none() {
                    cursor.anchor = update.anchor;
                }
                update.capabilities.update_to(&mut cursor.capabilities);
            },
            SessionUpdate::SessionRewound(update) => {
                self.rewind_to(&update.cursor_id);
            },
            SessionUpdate::ConfigOptionUpdate(update) => {
                self.set_config_options(update.config_options)
            },
            SessionUpdate::Plan(update) => self.plan = update.entries,
            SessionUpdate::AvailableCommandsUpdate(update) => {
                self.available_commands = update.available_commands
            },
            SessionUpdate::SessionInfoUpdate(update) => {
                update.title.update_to(&mut self.session_title)
            },
            SessionUpdate::UsageUpdate(_) | SessionUpdate::Notice(_) => {},
            _ => return self.receive_message(notification),
        }
        None
    }

    fn receive_message(&mut self, notification: SessionNotification) -> Option<usize> {
        if let Some((index, block)) = self.match_user_echo(&notification) {
            self.messages[index].updates[block] = notification;
            return Some(index);
        }
        if let SessionUpdate::SessionMessage(_) = &notification.update {
            return self.receive_subagent_message(notification);
        }
        if let SessionUpdate::SessionMessageChunk(_) = &notification.update {
            return self.receive_subagent_chunk(notification);
        }
        if matches!(&notification.update, SessionUpdate::SubagentUpdate(_)) {
            return self.receive_subagent(notification);
        }
        if matches!(
            &notification.update,
            SessionUpdate::ToolCall(_) | SessionUpdate::ToolCallUpdate(_)
        ) {
            return Some(self.receive_tool_call(notification));
        }
        if matches!(
            &notification.update,
            SessionUpdate::CompactionUpdate(_) | SessionUpdate::CompactionSummaryChunk(_)
        ) {
            self.end_segment();
            return Some(self.receive_compaction(notification));
        }
        let chunk = streamed_content(&notification.update);
        if let Some((role, chunk)) = chunk
            && (role == Role::User || matches!(chunk.content, ContentBlock::Text(_)))
        {
            let text = match &chunk.content {
                ContentBlock::Text(content) => content.text.as_str(),
                _ => "",
            };
            let replay_row = if role == Role::User && !self.is_busy() {
                chunk.message_id.as_ref().and_then(|id| self.user_row(id))
            } else {
                None
            };
            let stream = self.stream.filter(|&index| {
                index + 1 == self.messages.len()
                    && self.messages[index].role == role
                    && self.messages[index].updates.last().is_some_and(|previous| {
                        previous.session_id == notification.session_id
                            && streamed_content(&previous.update).is_some_and(|(_, previous)| {
                                previous.message_id == chunk.message_id
                            })
                    })
            });
            if let Some(index) = replay_row.or(stream) {
                self.messages[index].text.push_str(text);
                self.messages[index].updates.push(notification);
                return Some(index);
            }
            self.stream = Some(self.messages.len());
            if role == Role::User {
                self.plan.clear();
                if let Some(id) = &chunk.message_id {
                    let confirmed =
                        self.local_prompt.is_none_or(|row| self.messages[row].user_id().is_some());
                    self.record_user_row(id, self.messages.len(), confirmed);
                }
            }
            self.messages.push(Message {
                role,
                text: text.into(),
                updates: vec![notification],
                compaction: None,
                tool_call: None,
                subagent: None,
            });
        } else {
            self.end_segment();
            self.messages.push(Message {
                role: Role::Event,
                text: String::new(),
                updates: vec![notification],
                compaction: None,
                tool_call: None,
                subagent: None,
            });
        }
        Some(self.messages.len() - 1)
    }

    fn ensure_subagent_message(&mut self, session_id: SessionId) -> Option<usize> {
        if let Some(&index) = self.subagents.get(&session_id) {
            return Some(index);
        }
        self.end_segment();
        let index = self.messages.len();
        self.messages.push(Message {
            role: Role::Event,
            text: String::new(),
            updates: Vec::new(),
            compaction: None,
            tool_call: None,
            subagent: Some(SubagentState::new(session_id.clone())),
        });
        self.subagents.insert(session_id, index);
        Some(index)
    }

    fn subagent_route(&mut self, parent: &SessionId, id: &MessageId) -> &mut SubagentMessageRoute {
        self.subagent_message_route
            .entry((parent.clone(), id.clone()))
            .or_insert_with(|| SubagentMessageRoute::new(self.messages.len()))
    }

    fn receive_subagent_message(&mut self, notification: SessionNotification) -> Option<usize> {
        let SessionUpdate::SessionMessage(msg) = notification.update else {
            return None;
        };
        let route = self.subagent_route(&notification.session_id, &msg.message_id);
        msg.sender_session_id.update_to(&mut route.sender);
        msg.recipient_session_id.update_to(&mut route.recipient);
        let subagent_session_id = route.route(&notification.session_id)?.clone();
        let pending = std::mem::take(&mut route.pending);
        let index = self.ensure_subagent_message(subagent_session_id)?;
        let subagent = self.messages[index].subagent.as_mut()?;
        match msg.content {
            MaybeUndefined::Value(content) => {
                let mut text = String::new();
                for block in content {
                    if let ContentBlock::Text(content) = block {
                        if text.is_empty() {
                            text = content.text;
                        } else {
                            text.push_str(&content.text);
                        }
                    }
                }
                subagent.upsert_message(msg.message_id.clone(), text);
            },
            MaybeUndefined::Null => {
                subagent.upsert_message(msg.message_id.clone(), String::new());
            },
            MaybeUndefined::Undefined => {},
        }
        for text in pending {
            subagent.append_chunk(&msg.message_id, &text);
        }
        Some(index)
    }

    fn receive_subagent_chunk(&mut self, notification: SessionNotification) -> Option<usize> {
        let SessionUpdate::SessionMessageChunk(chunk) = notification.update else {
            return None;
        };
        let text = match chunk.content {
            ContentBlock::Text(content) => content.text,
            _ => return None,
        };
        if text.is_empty() {
            return None;
        }
        let route = self.subagent_route(&notification.session_id, &chunk.message_id);
        let Some(subagent_session_id) = route.route(&notification.session_id).cloned() else {
            route.pending.push(text);
            return None;
        };
        let index = self.ensure_subagent_message(subagent_session_id)?;
        let subagent = self.messages[index].subagent.as_mut()?;
        subagent.append_chunk(&chunk.message_id, &text);
        Some(index)
    }

    fn receive_subagent(&mut self, notification: SessionNotification) -> Option<usize> {
        let SessionUpdate::SubagentUpdate(update) = notification.update else {
            return None;
        };
        let index = self.ensure_subagent_message(update.session_id.clone())?;
        let message = &mut self.messages[index];
        let subagent = message.subagent.as_mut()?;
        subagent.update_metadata(update);
        message.text = subagent.description().unwrap_or_default().into();
        Some(index)
    }

    fn receive_tool_call(&mut self, notification: SessionNotification) -> usize {
        let id = match &notification.update {
            SessionUpdate::ToolCall(call) => call.tool_call_id.clone(),
            SessionUpdate::ToolCallUpdate(update) => update.tool_call_id.clone(),
            _ => unreachable!(),
        };
        let key = (notification.session_id.clone(), id.clone());
        let index = match self.tools.get(&key) {
            Some(index) => *index,
            None => {
                self.end_segment();
                let index = self.messages.len();
                self.messages.push(Message {
                    role: Role::Event,
                    text: String::new(),
                    updates: Vec::new(),
                    compaction: None,
                    tool_call: None,
                    subagent: None,
                });
                self.tools.insert(key, index);
                index
            },
        };
        let message = &mut self.messages[index];
        let tool =
            message.tool_call.get_or_insert_with(|| ToolCallState::new(ToolCall::new(id, "")));
        match &notification.update {
            SessionUpdate::ToolCall(call) => tool.replace(call.clone()),
            SessionUpdate::ToolCallUpdate(update) => tool.update(update.fields.clone()),
            _ => unreachable!(),
        }
        message.updates.clear();
        message.updates.push(notification);
        index
    }

    fn receive_compaction(&mut self, notification: SessionNotification) -> usize {
        let id = match &notification.update {
            SessionUpdate::CompactionUpdate(update) => &update.compaction_id,
            SessionUpdate::CompactionSummaryChunk(chunk) => &chunk.compaction_id,
            _ => unreachable!("only compaction notifications reach this handler"),
        };
        let index = self
            .messages
            .iter()
            .position(|message| {
                message.compaction.as_ref().is_some_and(|state| &state.compaction_id == id)
                    && message
                        .updates
                        .first()
                        .is_some_and(|first| first.session_id == notification.session_id)
            })
            .unwrap_or_else(|| {
                self.messages.push(Message {
                    role: Role::Event,
                    text: String::new(),
                    updates: Vec::new(),
                    compaction: None,
                    tool_call: None,
                    subagent: None,
                });
                self.messages.len() - 1
            });
        let message = &mut self.messages[index];
        let state = message
            .compaction
            .get_or_insert_with(|| CompactionUpdate::new(id.clone(), CompactionStatus::InProgress));
        match &notification.update {
            SessionUpdate::CompactionUpdate(patch) => {
                state.status = patch.status.clone();
                if !patch.summary.is_undefined() {
                    state.summary = patch.summary.clone();
                }
                if !patch.error.is_undefined() {
                    state.error = patch.error.clone();
                }
                if !patch.meta.is_undefined() {
                    state.meta = patch.meta.clone();
                }
            },
            SessionUpdate::CompactionSummaryChunk(chunk) => {
                if let MaybeUndefined::Value(summary) = &mut state.summary {
                    summary.push(chunk.content.clone());
                } else {
                    state.summary = MaybeUndefined::Value(vec![chunk.content.clone()]);
                }
            },
            _ => unreachable!(),
        }
        message.updates.push(notification);
        index
    }

    pub fn end_segment(&mut self) {
        self.stream = None;
        self.echo_block = None;
    }

    pub fn finish(&mut self, error: Option<String>) {
        self.end_segment();
        for message in &mut self.messages {
            if let Some(tool) = &mut message.tool_call {
                tool.finish();
            }
        }
        self.local_prompt = None;
        self.error = error;
    }

    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn set_title(&mut self, title: Option<String>) {
        self.session_title = title;
    }

    pub fn title(&self) -> Option<&str> {
        self.session_title.as_deref()
    }

    pub fn display_title(&self) -> String {
        if let Some(title) = self.title().filter(|title| !title.trim().is_empty()) {
            return title.to_owned();
        }
        self.messages
            .iter()
            .find(|message| message.role == Role::User && !message.text.trim().is_empty())
            .map(|message| {
                let line = message.text.lines().next().unwrap_or_default();
                let mut title: String = line.chars().take(24).collect();
                if line.chars().count() > 24 {
                    title.push('…');
                }
                title
            })
            .unwrap_or_else(|| text::new_conversation().into())
    }
}

fn user_chunk(notification: &SessionNotification) -> Option<&ContentChunk> {
    match &notification.update {
        SessionUpdate::UserMessageChunk(chunk) => Some(chunk),
        _ => None,
    }
}

fn streamed_content(update: &SessionUpdate) -> Option<(Role, &ContentChunk)> {
    match update {
        SessionUpdate::AgentMessageChunk(chunk) => Some((Role::Assistant, chunk)),
        SessionUpdate::AgentThoughtChunk(chunk) => Some((Role::Thought, chunk)),
        SessionUpdate::UserMessageChunk(chunk) => Some((Role::User, chunk)),
        _ => None,
    }
}
