use std::fmt::Debug;

use agent_client_protocol::v1::schema::{
    CompactionUpdate, ContentBlock, EmbeddedResourceResource, NoticeSeverity, SessionUpdate,
};
use serde::Serialize;

use crate::i18n::conversation as text;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdateDisplay {
    title: String,
    body: String,
}

impl UpdateDisplay {
    pub fn into_parts(self) -> (String, String) {
        (self.title, self.body)
    }
}

pub fn code_block(language: impl AsRef<str>, text: impl AsRef<str>) -> String {
    let language = language.as_ref();
    let text = text.as_ref();
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    format!("{fence}{language}\n{text}\n{fence}")
}

fn json(value: &(impl Serialize + Debug)) -> String {
    match serde_json::to_string_pretty(value) {
        Ok(text) => code_block("json", &text),
        Err(error) => text::update_format_failed(error, format_args!("{value:#?}")),
    }
}

fn content(block: &ContentBlock) -> String {
    match block {
        ContentBlock::Text(text) => text.text.clone(),
        ContentBlock::Image(image) => text::media_type(text::image(), &image.mime_type),
        ContentBlock::Audio(audio) => text::media_type(text::audio(), &audio.mime_type),
        ContentBlock::ResourceLink(resource) => text::linked_resource(
            &resource.name,
            code_block("", &resource.uri),
            resource.description.as_deref().unwrap_or_default(),
        ),
        ContentBlock::Resource(resource) => match &resource.resource {
            EmbeddedResourceResource::TextResourceContents(text) => {
                text::resource_content(code_block("", &text.uri), code_block("", &text.text))
            },
            EmbeddedResourceResource::BlobResourceContents(blob) => {
                text::resource_content(code_block("", &blob.uri), json(blob))
            },
            other => json(other),
        },
        other => json(other),
    }
}

fn content_list(items: &[ContentBlock]) -> String {
    let text = items.iter().map(content).collect::<Vec<_>>().join("\n\n");
    if text.is_empty() { json(&items) } else { text }
}

impl From<&SessionUpdate> for UpdateDisplay {
    fn from(update: &SessionUpdate) -> Self {
        let (title, body) = match update {
            SessionUpdate::AgentMessageChunk(chunk) => {
                (text::reply_content().into(), content(&chunk.content))
            },
            SessionUpdate::UserMessageChunk(chunk) => {
                (text::user_content().into(), content(&chunk.content))
            },
            SessionUpdate::AgentThoughtChunk(chunk) => {
                (text::thought_content().into(), content(&chunk.content))
            },
            SessionUpdate::CurrentModeUpdate(update) => {
                (text::session_mode().into(), code_block("", &update.current_mode_id.0))
            },
            SessionUpdate::Notice(notice) => {
                let severity = match &notice.severity {
                    NoticeSeverity::Info => "info",
                    NoticeSeverity::Warning => "warning",
                    NoticeSeverity::Error => "error",
                    NoticeSeverity::Other(value) => value.as_str(),
                    _ => {
                        return Self { title: text::notice(&notice.title), body: json(notice) };
                    },
                };
                (
                    text::notice(&notice.title),
                    format!("{severity}\n\n{}", notice.description.as_deref().unwrap_or_default()),
                )
            },
            SessionUpdate::CompactionUpdate(update) => return Self::from(update),
            SessionUpdate::CompactionSummaryChunk(chunk) => {
                (text::compaction_summary().into(), content(&chunk.content))
            },
            SessionUpdate::SubagentUpdate(update) => {
                let mut parts = vec![code_block("", &update.session_id.0)];
                if let Some(title) = update.title.value() {
                    parts.push(title.clone());
                }
                if let Some(description) = update.description.value() {
                    parts.push(description.clone());
                }
                if let Some(state) = update.state.value() {
                    parts.push(json(state));
                }
                (text::subagent().into(), parts.join("\n\n"))
            },
            SessionUpdate::SessionMessage(message) => {
                let mut parts = vec![code_block("", &message.message_id.0)];
                if let Some(sender) = message.sender_session_id.value() {
                    parts.push(text::sender(sender));
                }
                if let Some(recipient) = message.recipient_session_id.value() {
                    parts.push(text::recipient(recipient));
                }
                if let Some(items) = message.content.value() {
                    parts.push(content_list(items));
                }
                (text::session_message().into(), parts.join("\n\n"))
            },
            SessionUpdate::SessionMessageChunk(chunk) => (
                text::session_message().into(),
                format!("{}\n\n{}", code_block("", &chunk.message_id.0), content(&chunk.content)),
            ),
            SessionUpdate::ToolCall(_) => (text::session_update_kind("tool_call"), json(update)),
            SessionUpdate::ToolCallUpdate(_) => {
                (text::session_update_kind("tool_call_update"), json(update))
            },
            SessionUpdate::AvailableCommandsUpdate(_) => {
                (text::session_update_kind("available_commands_update"), json(update))
            },
            SessionUpdate::ConfigOptionUpdate(_) => {
                (text::session_update_kind("config_option_update"), json(update))
            },
            SessionUpdate::SessionInfoUpdate(_) => {
                (text::session_update_kind("session_info_update"), json(update))
            },
            SessionUpdate::UsageUpdate(_) => {
                (text::session_update_kind("usage_update"), json(update))
            },
            _ => (text::session_update().into(), json(update)),
        };
        Self { title, body }
    }
}

pub fn compaction_parts(update: &CompactionUpdate) -> (String, Option<String>) {
    let summary = update
        .summary
        .value()
        .map(|items| items.iter().map(content).collect::<Vec<_>>().join("\n\n"))
        .unwrap_or_default();
    (summary, update.error.value().map(json))
}

impl From<&CompactionUpdate> for UpdateDisplay {
    fn from(update: &CompactionUpdate) -> Self {
        let (title, error) = compaction_parts(update);
        let body = match error {
            Some(error) if !title.is_empty() => format!("{title}\n\n{error}"),
            Some(error) => error,
            None => title.clone(),
        };
        Self { title, body }
    }
}
