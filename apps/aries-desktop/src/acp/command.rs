use std::path::PathBuf;

use agent_client_protocol::v1::schema::{
    ContentBlock, ForkSessionRequest, LoadSessionRequest, RewindSessionRequest,
    SessionArchiveFilter, SessionId, SetSessionConfigOptionRequest, SetSessionTitleRequest,
};

#[derive(Debug)]
pub enum Command {
    NewSession(PathBuf),
    ListSessions(Option<SessionArchiveFilter>),
    SetSessionTitle(Box<SetSessionTitleRequest>),
    ArchiveSession(SessionId),
    UnarchiveSession(SessionId),
    ForkSession(Box<ForkSessionRequest>),
    RewindSession(Box<RewindSessionRequest>),
    DeleteSessions(Vec<SessionId>),
    LoadSession(Box<LoadSessionRequest>),
    SetSessionConfigOption(Box<SetSessionConfigOptionRequest>),
    Prompt { session_id: SessionId, content: Vec<ContentBlock> },
    Cancel,
}

impl Command {
    pub fn prompt(session_id: SessionId, content: Vec<ContentBlock>) -> Self {
        Self::Prompt { session_id, content }
    }

    pub fn rewind(request: RewindSessionRequest) -> Self {
        Self::RewindSession(Box::new(request))
    }

    pub fn cancel() -> Self {
        Self::Cancel
    }
}
