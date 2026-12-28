mod events;
mod message;

use std::collections::HashMap;

use agent_client_protocol::v1::schema::{
    AvailableCommand, CompactionUpdate, MessageId, PlanEntry, SessionConfigOption, SessionId,
    SessionNotification, ToolCallId, ToolCallStatus,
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
    fn new(role: Role, text: String, updates: Vec<SessionNotification>) -> Self {
        Self { role, text, updates, compaction: None, tool_call: None, subagent: None }
    }
}

#[derive(Debug, Default)]
struct MessageParticipants {
    sender: Option<SessionId>,
    recipient: Option<SessionId>,
}

#[derive(Debug, Default)]
pub struct Conversation {
    messages: Vec<Message>,
    busy: bool,
    error: Option<String>,
    session_title: Option<String>,
    available_commands: Vec<AvailableCommand>,
    config_options: Vec<SessionConfigOption>,
    plan: Vec<PlanEntry>,
    stream: Option<usize>,
    tools: HashMap<(SessionId, ToolCallId), usize>,
    subagents: HashMap<SessionId, usize>,
    subagent_message_route: HashMap<(SessionId, MessageId), MessageParticipants>,
    pending_subagent_chunks: HashMap<(SessionId, MessageId), Vec<String>>,
}

impl Conversation {
    pub fn messages(&self) -> &[Message] {
        &self.messages
    }
    pub fn tool_call_status(
        &self,
        session_id: &SessionId,
        id: &ToolCallId,
    ) -> Option<ToolCallStatus> {
        let index = self.tools.get(&(session_id.clone(), id.clone()))?;
        self.messages[*index].tool_call()?.status()
    }
    pub fn is_busy(&self) -> bool {
        self.busy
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

    pub fn end_segment(&mut self) {
        self.stream = None;
    }

    pub fn finish(&mut self, error: Option<String>) {
        self.end_segment();
        self.busy = false;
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
