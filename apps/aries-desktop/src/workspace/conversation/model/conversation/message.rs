use agent_client_protocol::v1::schema::{
    CompactionUpdate, ContentBlock, ContentChunk, SessionId, SessionNotification, SessionUpdate,
};

use crate::workspace::conversation::model::conversation::{Conversation, Message, Role};
use crate::workspace::conversation::model::subagent::SubagentState;
use crate::workspace::conversation::model::tool_call::ToolCallState;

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
        Self::new(Role::User, text, updates)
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

impl Conversation {
    pub fn begin_turn(&mut self, session_id: &SessionId, content: &[ContentBlock]) -> bool {
        if self.busy || content.is_empty() {
            return false;
        }
        self.end_segment();
        self.messages.push(Message::user(session_id, content));
        self.busy = true;
        self.error = None;
        true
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
}
