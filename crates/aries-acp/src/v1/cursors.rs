use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use agent_client_protocol::v1::schema::{
    CursorAnchor, CursorAnchorPosition, CursorCapabilities, CursorId, CursorMessageAnchor,
    CursorRewindCapabilities, CursorUpdate, MessageId,
};
use rig::completion::Message;

fn digest(messages: &[Message]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for message in messages {
        serde_json::to_string(message).unwrap_or_default().hash(&mut hasher);
    }
    hasher.finish()
}

#[derive(Clone, Debug)]
pub struct RewindCursor {
    cursor_id: CursorId,
    message_id: MessageId,
    history_keep: usize,
    context_keep: usize,
    context_digest: u64,
}

impl RewindCursor {
    fn new(id: usize, history_keep: usize, context_keep: usize, context_digest: u64) -> Self {
        let id: Arc<str> = id.to_string().into();
        Self {
            cursor_id: CursorId::new(id.clone()),
            message_id: MessageId::new(id),
            history_keep,
            context_keep,
            context_digest,
        }
    }

    pub fn message_id(&self) -> &MessageId {
        &self.message_id
    }

    pub fn update(&self) -> CursorUpdate {
        CursorUpdate::new(self.cursor_id.clone())
            .anchor(CursorAnchor::UserMessage(CursorMessageAnchor::new(
                self.message_id.clone(),
                CursorAnchorPosition::Before,
            )))
            .capabilities(CursorCapabilities::new().rewind(CursorRewindCapabilities::new()))
    }

    pub fn history_keep(&self) -> usize {
        self.history_keep
    }

    pub fn context_keep(&self) -> usize {
        self.context_keep
    }

    pub fn matches(&self, context: &[Message]) -> bool {
        context.len() >= self.context_keep
            && digest(&context[..self.context_keep]) == self.context_digest
    }
}

#[derive(Default)]
struct SessionCursors {
    next_id: usize,
    entries: Vec<RewindCursor>,
}

#[derive(Default)]
pub struct Cursors {
    enabled: AtomicBool,
    sessions: Mutex<HashMap<String, SessionCursors>>,
}

impl Cursors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn enable(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
    }

    pub fn enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    pub fn add(
        &self,
        session_id: &str,
        index: usize,
        context: &[Message],
        previous: Option<RewindCursor>,
    ) -> RewindCursor {
        let context_digest = digest(context);
        let mut sessions = self.sessions.lock().expect("cursor table poisoned");
        let session = sessions.entry(session_id.to_owned()).or_default();
        let cursor = previous
            .filter(|cursor| {
                cursor.context_keep == context.len() && cursor.context_digest == context_digest
            })
            .unwrap_or_else(|| {
                let id = index.max(session.next_id);
                session.next_id = id + 1;
                RewindCursor::new(id, index, context.len(), context_digest)
            });
        session.entries.push(cursor.clone());
        cursor
    }

    pub fn find(&self, session_id: &str, cursor_id: &CursorId) -> Option<RewindCursor> {
        self.sessions
            .lock()
            .expect("cursor table poisoned")
            .get(session_id)?
            .entries
            .iter()
            .find(|cursor| &cursor.cursor_id == cursor_id)
            .cloned()
    }

    pub fn remove(&self, session_id: &str, cursor_id: &CursorId) {
        if let Some(cursors) =
            self.sessions.lock().expect("cursor table poisoned").get_mut(session_id)
        {
            cursors.entries.retain(|cursor| &cursor.cursor_id != cursor_id);
        }
    }

    pub fn retain_before(&self, session_id: &str, history_keep: usize) {
        if let Some(cursors) =
            self.sessions.lock().expect("cursor table poisoned").get_mut(session_id)
        {
            cursors.entries.retain(|cursor| cursor.history_keep < history_keep);
        }
    }

    pub fn take_for_replay(&self, session_id: &str) -> HashMap<usize, RewindCursor> {
        let mut sessions = self.sessions.lock().expect("cursor table poisoned");
        let Some(session) = sessions.get_mut(session_id) else { return HashMap::new() };
        session.entries.drain(..).map(|cursor| (cursor.history_keep, cursor)).collect()
    }
}
