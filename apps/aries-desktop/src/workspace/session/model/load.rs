use std::path::Path;

use agent_client_protocol::v1::schema::{
    SessionId, SessionInfo, SessionNotification, SessionUpdate, UsageUpdate,
};

use crate::workspace::conversation::model::Conversation;

#[derive(Debug)]
pub struct SessionLoad {
    session: SessionInfo,
    conversation: Conversation,
    context_usage: Option<UsageUpdate>,
}

impl SessionLoad {
    pub fn new(session: SessionInfo) -> Self {
        let mut conversation = Conversation::default();
        conversation.set_title(session.title.clone());
        Self { session, conversation, context_usage: None }
    }

    pub fn set_title(&mut self, title: String) {
        self.session.title = Some(title.clone());
        self.conversation.set_title(Some(title));
    }

    pub fn session_id(&self) -> &SessionId {
        &self.session.session_id
    }

    pub fn directory(&self) -> &Path {
        &self.session.cwd
    }

    pub fn receive(&mut self, notification: SessionNotification) {
        if notification.session_id != self.session.session_id {
            return;
        }
        if let SessionUpdate::UsageUpdate(usage) = notification.update {
            self.context_usage = Some(usage);
        } else {
            let _ = self.conversation.receive(notification);
        }
    }

    pub fn into_parts(mut self) -> (SessionInfo, Conversation, Option<UsageUpdate>) {
        self.conversation.format_history_user_messages();
        (self.session, self.conversation, self.context_usage)
    }
}
