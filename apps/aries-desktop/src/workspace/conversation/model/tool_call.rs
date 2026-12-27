use agent_client_protocol::v1::schema::{
    ToolCall, ToolCallId, ToolCallStatus, ToolCallUpdateFields,
};

use crate::i18n::conversation as text;

#[derive(Clone, Debug)]
pub struct ToolCallState {
    call: ToolCall,
    has_status: bool,
}

impl ToolCallState {
    pub fn from_id(id: ToolCallId) -> Self {
        Self { call: ToolCall::new(id, ""), has_status: false }
    }

    pub fn call(&self) -> &ToolCall {
        &self.call
    }

    pub fn status(&self) -> Option<ToolCallStatus> {
        self.has_status.then_some(self.call.status)
    }

    pub fn update(&mut self, update: ToolCallUpdateFields) {
        self.has_status |= update.status.is_some();
        self.call.update(update);
    }

    pub fn replace(&mut self, call: ToolCall) {
        self.call = call;
        self.has_status = true;
    }

    pub fn title(&self) -> &str {
        if !self.call.title.trim().is_empty() {
            &self.call.title
        } else {
            self.call
                .name
                .as_deref()
                .filter(|name| !name.trim().is_empty())
                .unwrap_or_else(|| text::tool_call())
        }
    }
}
