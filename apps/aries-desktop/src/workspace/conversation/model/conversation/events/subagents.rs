use agent_client_protocol::schema::MaybeUndefined;
use agent_client_protocol::v1::schema::{
    ContentBlock, SessionId, SessionMessage, SessionMessageChunk, SubagentUpdate,
};

use crate::workspace::conversation::model::conversation::{
    Conversation, Message, MessageParticipants, Role,
};
use crate::workspace::conversation::model::subagent::SubagentState;

impl MessageParticipants {
    fn route(&self, parent: &SessionId) -> Option<&SessionId> {
        self.sender
            .as_ref()
            .filter(|id| *id != parent)
            .or_else(|| self.recipient.as_ref().filter(|id| *id != parent))
    }
}

impl Conversation {
    fn ensure_subagent_message(&mut self, session_id: SessionId) -> Option<usize> {
        if let Some(&index) = self.subagents.get(&session_id) {
            return Some(index);
        }
        self.end_segment();
        let index = self.messages.len();
        let mut message = Message::new(Role::Event, String::new(), Vec::new());
        message.subagent = Some(SubagentState::new(session_id.clone()));
        self.messages.push(message);
        self.subagents.insert(session_id, index);
        Some(index)
    }
}

pub fn receive_message(
    conversation: &mut Conversation,
    parent: SessionId,
    msg: SessionMessage,
) -> Option<usize> {
    let route_key = (parent, msg.message_id.clone());
    let participants = conversation.subagent_message_route.entry(route_key.clone()).or_default();
    msg.sender_session_id.update_to(&mut participants.sender);
    msg.recipient_session_id.update_to(&mut participants.recipient);
    let subagent_session_id = participants.route(&route_key.0)?.clone();
    let index = conversation.ensure_subagent_message(subagent_session_id)?;
    let subagent = conversation.messages[index].subagent.as_mut()?;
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
    if let Some(pending) = conversation.pending_subagent_chunks.remove(&route_key) {
        for text in pending {
            subagent.append_chunk(&msg.message_id, text);
        }
    }
    Some(index)
}

pub fn receive_chunk(
    conversation: &mut Conversation,
    parent: SessionId,
    chunk: SessionMessageChunk,
) -> Option<usize> {
    let text = match chunk.content {
        ContentBlock::Text(content) => content.text,
        _ => return None,
    };
    if text.is_empty() {
        return None;
    }
    let route_key = (parent, chunk.message_id.clone());
    let Some(subagent_session_id) = conversation
        .subagent_message_route
        .get(&route_key)
        .and_then(|participants| participants.route(&route_key.0))
        .cloned()
    else {
        conversation.pending_subagent_chunks.entry(route_key).or_default().push(text);
        return None;
    };
    let index = conversation.ensure_subagent_message(subagent_session_id)?;
    let subagent = conversation.messages[index].subagent.as_mut()?;
    subagent.append_chunk(&chunk.message_id, text);
    Some(index)
}

pub fn receive_update(conversation: &mut Conversation, update: SubagentUpdate) -> Option<usize> {
    let index = conversation.ensure_subagent_message(update.session_id.clone())?;
    let message = &mut conversation.messages[index];
    let subagent = message.subagent.as_mut()?;
    subagent.update_metadata(update);
    message.text = subagent.description().unwrap_or_default().into();
    Some(index)
}
