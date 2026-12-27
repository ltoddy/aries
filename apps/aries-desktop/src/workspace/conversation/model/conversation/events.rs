mod subagents;

use agent_client_protocol::schema::MaybeUndefined;
use agent_client_protocol::v1::schema::{
    CompactionStatus, CompactionUpdate, ContentBlock, ContentChunk, SessionNotification,
    SessionUpdate, ToolCall,
};

use crate::workspace::conversation::model::conversation::{Conversation, Message, Role};
use crate::workspace::conversation::model::tool_call::ToolCallState;

impl Conversation {
    pub fn receive(&mut self, notification: SessionNotification) -> Option<usize> {
        match notification.update {
            SessionUpdate::ConfigOptionUpdate(update) => {
                self.set_config_options(update.config_options);
                None
            },
            SessionUpdate::Plan(ref update) => {
                self.plan = update.entries.clone();
                None
            },
            SessionUpdate::UsageUpdate(_) | SessionUpdate::Notice(_) => None,
            SessionUpdate::SessionMessage(message) => {
                subagents::receive_message(self, notification.session_id, message)
            },
            SessionUpdate::SessionMessageChunk(chunk) => {
                subagents::receive_chunk(self, notification.session_id, chunk)
            },
            SessionUpdate::SubagentUpdate(update) => subagents::receive_update(self, update),
            SessionUpdate::ToolCall(_) | SessionUpdate::ToolCallUpdate(_) => {
                Some(self.receive_tool_call(notification))
            },
            SessionUpdate::AvailableCommandsUpdate(update) => {
                self.available_commands = update.available_commands;
                None
            },
            SessionUpdate::SessionInfoUpdate(update) => {
                update.title.update_to(&mut self.session_title);
                None
            },
            SessionUpdate::CompactionUpdate(_) | SessionUpdate::CompactionSummaryChunk(_) => {
                self.end_segment();
                Some(self.receive_compaction(notification))
            },
            _ => Some(self.receive_message(notification)),
        }
    }

    fn receive_message(&mut self, notification: SessionNotification) -> usize {
        let chunk = streamed_content(&notification.update);
        if let Some((role, chunk)) = chunk
            && (role == Role::User || matches!(chunk.content, ContentBlock::Text(_)))
        {
            let text = match &chunk.content {
                ContentBlock::Text(content) => content.text.as_str(),
                _ => "",
            };
            if let Some(index) = self.stream
                && index + 1 == self.messages.len()
                && self.messages[index].role == role
                && self.messages[index].updates.last().is_some_and(|previous| {
                    previous.session_id == notification.session_id
                        && streamed_content(&previous.update)
                            .is_some_and(|(_, previous)| previous.message_id == chunk.message_id)
                })
            {
                self.messages[index].text.push_str(text);
                self.messages[index].updates.push(notification);
                return index;
            }
            self.stream = Some(self.messages.len());
            if role == Role::User {
                self.plan.clear();
            }
            self.messages.push(Message::new(role, text.into(), vec![notification]));
        } else {
            self.end_segment();
            self.messages.push(Message::new(Role::Event, String::new(), vec![notification]));
        }
        self.messages.len() - 1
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
                self.messages.push(Message::new(Role::Event, String::new(), Vec::new()));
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
                self.messages.push(Message::new(Role::Event, String::new(), Vec::new()));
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
}

fn streamed_content(update: &SessionUpdate) -> Option<(Role, &ContentChunk)> {
    match update {
        SessionUpdate::AgentMessageChunk(chunk) => Some((Role::Assistant, chunk)),
        SessionUpdate::AgentThoughtChunk(chunk) => Some((Role::Thought, chunk)),
        SessionUpdate::UserMessageChunk(chunk) => Some((Role::User, chunk)),
        _ => None,
    }
}
