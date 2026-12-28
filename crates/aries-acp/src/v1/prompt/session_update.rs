use std::collections::HashMap;
use std::collections::hash_map::Entry;

use agent_client_protocol::schema::MaybeUndefined;
use agent_client_protocol::v1::schema::{
    self, AudioContent, BlobResourceContents, CompactionStatus, CompactionUpdate, Content,
    ContentBlock, ContentChunk, Diff, EmbeddedResource, EmbeddedResourceResource, ImageContent,
    MessageId, ResourceLink, SessionId, SessionInfoUpdate, SessionMessage, SessionMessageChunk,
    SessionUpdate, SubagentUpdate, Terminal, TextContent, TextResourceContents, ToolCallContent,
    ToolCallId, ToolCallLocation, ToolCallStatus, ToolCallUpdate, ToolCallUpdateFields, ToolKind,
    UsageUpdate,
};
use aries_communicate::AgentEvent;
use aries_runtime::tools::{
    agent, bash, batch, codesearch, edit, glob, grep, monitor, multiedit, read, skill, task_output,
    task_stop, update_plan, webfetch, websearch, write,
};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rig::agent::{CompletionCall, MultiTurnStreamItem, PromptResponse};
use rig::completion::Message;
use rig::message::{
    AssistantContent, Audio, CallId, DocumentContent, DocumentData, DocumentSourceKind, Image,
    MimeType, ToolCall, ToolFunction, ToolResult, ToolResultContent, UserContent, Video,
};
use rig::streaming::{Item, StreamEvent};
use serde_json::Value;

use crate::v1::prompt::plan::PlanEntry;

#[derive(Debug, Default)]
pub struct SessionUpdateState {
    calls: HashMap<CallId, ToolFunction>,
    result_items: HashMap<CallId, Vec<Value>>,
}

#[derive(Clone, Debug, Default)]
pub struct SessionUpdates(Vec<SessionUpdate>);

impl SessionUpdates {
    pub fn from_event(
        event: AgentEvent,
        context_window: u64,
        state: &mut SessionUpdateState,
    ) -> Self {
        match event {
            AgentEvent::Notification(text) => Self(vec![SessionUpdate::AgentMessageChunk(
                ContentChunk::new(ContentBlock::Text(TextContent::new(text).annotations(None)))
                    .message_id(None),
            )]),
            AgentEvent::StreamItem(stream_item) => match *stream_item {
                MultiTurnStreamItem::StreamAssistantItem(v) => {
                    Self(Self::from_stream_assistant_content(v, &mut state.calls))
                },
                MultiTurnStreamItem::ToolCall { tool_call } => {
                    Self(Self::from_tool_call(tool_call, &mut state.calls))
                },
                MultiTurnStreamItem::ToolExecutionStarted { tool_call } => {
                    Self(Self::from_tool_execution_started(tool_call, &mut state.calls))
                },
                MultiTurnStreamItem::ToolResultItem { tool_result, count, .. } => {
                    Self(Self::from_tool_result_item(tool_result, count, state))
                },
                MultiTurnStreamItem::ToolExecutionCommitted { tool_call } => {
                    Self(Self::from_tool_execution_committed(tool_call, &mut state.calls))
                },
                MultiTurnStreamItem::ToolResult { tool_result } => {
                    Self(Self::from_stream_tool_result(tool_result, state))
                },
                MultiTurnStreamItem::CompletionCall(call) => {
                    Self(Self::from_completion_call(call, context_window))
                },
                MultiTurnStreamItem::ModelTurnRetried { turn: _ } => Default::default(),
                MultiTurnStreamItem::FinalResponse(res) => {
                    Self(Self::from_final_response(res, context_window))
                },
                _ => Self::default(),
            },
            AgentEvent::Compaction(compaction) => Self(vec![Self::from_compaction(compaction)]),
            AgentEvent::SessionInfoUpdate { title, updated_at } => {
                Self(vec![SessionUpdate::SessionInfoUpdate(
                    SessionInfoUpdate::new().title(title).updated_at(updated_at),
                )])
            },
            AgentEvent::SubagentUpdate(subagent_update) => {
                Self(vec![Self::from_subagent_update(subagent_update)])
            },
            AgentEvent::SessionMessage(message) => Self(vec![Self::from_session_message(message)]),
            AgentEvent::SessionMessageChunk(chunk) => {
                Self(vec![Self::from_session_message_chunk(*chunk)])
            },
        }
    }

    pub fn from_history(messages: Vec<Message>) -> Self {
        let mut calls = HashMap::new();

        let updates = messages
            .into_iter()
            .flat_map(|message| Self::from_message(message, &mut calls))
            .collect();
        Self(updates)
    }

    fn from_stream_assistant_content(
        content: Item<StreamEvent>,
        calls: &mut HashMap<CallId, ToolFunction>,
    ) -> Vec<SessionUpdate> {
        match content {
            Item::Event(event) => match event {
                StreamEvent::Start { part: _, kind: _, name: _ } => {},
                StreamEvent::Text { part: _, text } => {
                    return vec![SessionUpdate::AgentMessageChunk(
                        ContentChunk::new(ContentBlock::Text(
                            TextContent::new(text).annotations(None),
                        ))
                        .message_id(None),
                    )];
                },
                StreamEvent::Reasoning { part: _, text } => {
                    return vec![SessionUpdate::AgentThoughtChunk(
                        ContentChunk::new(ContentBlock::Text(
                            TextContent::new(text).annotations(None),
                        ))
                        .message_id(None),
                    )];
                },
                StreamEvent::Arguments { part: _, json: _ } => {},
                StreamEvent::End { part: _, content } => match content {
                    AssistantContent::Text(_text) => {},
                    AssistantContent::ToolCall(tool_call) => {
                        return Self::from_tool_call(tool_call, calls);
                    },
                    AssistantContent::Reasoning(_reasoning) => {},
                    AssistantContent::Image(_image) => {},
                    AssistantContent::Opaque(_) => {},
                    _ => {},
                },
            },
            Item::Unknown(_payload) => {},
        }

        vec![]
    }

    fn from_tool_call(
        tool_call: ToolCall,
        calls: &mut HashMap<CallId, ToolFunction>,
    ) -> Vec<SessionUpdate> {
        let ToolCall { id, function, native: _ } = tool_call;
        let Entry::Vacant(entry) = calls.entry(id) else {
            return vec![];
        };
        let tool_call_id = ToolCallId::new(entry.key().to_string());
        let function = entry.insert(function);

        let (title, content) = parse_tool_call(function);
        let name = function.name.as_str();
        let tc = schema::ToolCall::new(tool_call_id, title)
            .name(name.to_owned())
            .kind(tool_kind(name))
            .status(ToolCallStatus::Pending)
            .content(content)
            .locations(locations(function))
            .raw_input(Value::Object(function.arguments.clone()));

        vec![SessionUpdate::ToolCall(tc)]
    }

    fn from_tool_execution_started(
        tool_call: ToolCall,
        calls: &mut HashMap<CallId, ToolFunction>,
    ) -> Vec<SessionUpdate> {
        let ToolCall { id, function, native: _ } = tool_call;
        let tool_call_id = ToolCallId::new(id.to_string());
        let function = match calls.entry(id) {
            Entry::Vacant(entry) => entry.insert(function),
            Entry::Occupied(_) => {
                let fields = ToolCallUpdateFields::new().status(ToolCallStatus::InProgress);
                return vec![SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
                    tool_call_id,
                    fields,
                ))];
            },
        };

        let (title, content) = parse_tool_call(function);
        let name = function.name.as_str();
        let tc = schema::ToolCall::new(tool_call_id, title)
            .name(name.to_owned())
            .kind(tool_kind(name))
            .status(ToolCallStatus::InProgress)
            .content(content)
            .locations(locations(function))
            .raw_input(Value::Object(function.arguments.clone()));

        vec![SessionUpdate::ToolCall(tc)]
    }

    fn from_tool_result_item(
        tool_result: ToolResult,
        count: usize,
        state: &mut SessionUpdateState,
    ) -> Vec<SessionUpdate> {
        let plan = if count == 1 { Self::from_plan_result(&tool_result) } else { None };
        let ToolResult { call, content, .. } = tool_result;
        let mut display = state.calls.get(&call).map_or_else(Vec::new, |f| parse_tool_call(f).1);
        let content = match (count, content.as_slice()) {
            (2.., [ToolResultContent::Json { value }]) => {
                let items = state.result_items.entry(call.clone()).or_default();
                items.push(value.clone());
                vec![ToolResultContent::json(Value::Array(items.clone()))]
            },
            _ => content,
        };
        let (blocks, raw_output) = Self::from_tool_output(content);
        display.extend(blocks);

        let fields = ToolCallUpdateFields::new().content(display).raw_output(raw_output);
        let mut updates = vec![SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
            ToolCallId::new(call.to_string()),
            fields,
        ))];
        updates.extend(plan);
        updates
    }

    fn from_plan_result(tool_result: &ToolResult) -> Option<SessionUpdate> {
        if tool_result.name.as_str() != update_plan::NAME || tool_result.is_error {
            return None;
        }
        let [output] = tool_result.content.as_slice() else {
            return None;
        };
        let plan =
            serde_json::from_value::<update_plan::UpdatePlanOutput>(output.as_json()?.clone())
                .ok()?;
        let entries = plan.items.into_iter().map(|entry| PlanEntry::new(entry).into()).collect();
        Some(SessionUpdate::Plan(schema::Plan::new(entries)))
    }

    fn from_tool_execution_committed(
        tool_call: ToolCall,
        calls: &mut HashMap<CallId, ToolFunction>,
    ) -> Vec<SessionUpdate> {
        calls.insert(tool_call.id, tool_call.function);
        vec![]
    }

    fn from_stream_tool_result(
        tool_result: ToolResult,
        state: &mut SessionUpdateState,
    ) -> Vec<SessionUpdate> {
        state.result_items.remove(&tool_result.call);
        let function = state.calls.remove(&tool_result.call);
        Self::from_tool_result(tool_result, function)
    }

    fn from_tool_result(
        tool_result: ToolResult,
        function: Option<ToolFunction>,
    ) -> Vec<SessionUpdate> {
        let (title, mut content, locations, arguments) = match function {
            Some(function) => {
                let (title, content) = parse_tool_call(&function);
                let locations = locations(&function);
                let arguments = Value::Object(function.arguments);
                (Some(title), content, Some(locations), Some(arguments))
            },
            None => (None, vec![], None, None),
        };
        let (output_content, raw_output) = Self::from_tool_output(tool_result.content);
        content.extend(output_content);

        let name = tool_result.name.as_str();
        let status =
            if tool_result.is_error { ToolCallStatus::Failed } else { ToolCallStatus::Completed };
        let fields = ToolCallUpdateFields::new()
            .kind(tool_kind(name))
            .status(status)
            .title(title)
            .name(name.to_owned())
            .content(content)
            .locations(locations)
            .raw_input(arguments)
            .raw_output(raw_output);

        vec![SessionUpdate::ToolCallUpdate(ToolCallUpdate::new(
            ToolCallId::new(tool_result.call.to_string()),
            fields,
        ))]
    }

    fn from_tool_output(output: Vec<ToolResultContent>) -> (Vec<ToolCallContent>, Option<Value>) {
        let raw_output = match output.as_slice() {
            [ToolResultContent::Json { value }] => Some(value.clone()),
            [ToolResultContent::Text(text)] => Some(Value::from(text.text.clone())),
            _ => serde_json::to_value(&output).ok(),
        };
        let content = output
            .into_iter()
            .map(|block| match block {
                ToolResultContent::Text(text) => ToolCallContent::from(text.text),
                ToolResultContent::Json { value } => ToolCallContent::from(value.to_string()),
                ToolResultContent::Image(image) => ToolCallContent::from(Self::from_image(image)),
            })
            .collect();
        (content, raw_output)
    }

    fn from_completion_call(call: CompletionCall, context_window: u64) -> Vec<SessionUpdate> {
        let total_tokens = call.usage.total_tokens.unwrap_or_default();
        vec![SessionUpdate::UsageUpdate(UsageUpdate::new(total_tokens, context_window).cost(None))]
    }

    fn from_final_response(mut res: PromptResponse, context_window: u64) -> Vec<SessionUpdate> {
        res.completion_calls
            .pop()
            .map(|call| Self::from_completion_call(call, context_window))
            .unwrap_or_default()
    }

    fn from_compaction(compaction: aries_communicate::Compaction) -> SessionUpdate {
        let status = match compaction.status {
            aries_communicate::CompactionStatus::InProgress => CompactionStatus::InProgress,
            aries_communicate::CompactionStatus::Completed => CompactionStatus::Completed,
            aries_communicate::CompactionStatus::Failed => CompactionStatus::Failed,
            aries_communicate::CompactionStatus::Cancelled => CompactionStatus::Cancelled,
        };

        SessionUpdate::CompactionUpdate(
            CompactionUpdate::new(compaction.id, status)
                .summary(vec![ContentBlock::Text(
                    TextContent::new(compaction.summary).annotations(None),
                )])
                .error(MaybeUndefined::default())
                .meta(MaybeUndefined::default()),
        )
    }

    fn from_subagent_update(subagent_update: aries_communicate::SubagentUpdate) -> SessionUpdate {
        SessionUpdate::SubagentUpdate(
            SubagentUpdate::new(subagent_update.session_id)
                .title(subagent_update.title)
                .description(subagent_update.description)
                .capabilities(MaybeUndefined::default())
                .state(MaybeUndefined::default())
                .cwd(MaybeUndefined::default())
                .additional_directories(MaybeUndefined::default())
                .meta(MaybeUndefined::default()),
        )
    }

    fn from_session_message(message: aries_communicate::SessionMessage) -> SessionUpdate {
        SessionUpdate::SessionMessage(
            SessionMessage::new(message.message_id)
                .sender_session_id(SessionId::new(message.sender_session_id))
                .recipient_session_id(SessionId::new(message.recipient_session_id))
                .sender_message_id(MessageId::new(message.sender_message_id))
                .recipient_message_id(MessageId::new(message.recipient_message_id))
                .content(MaybeUndefined::default())
                .meta(MaybeUndefined::default()),
        )
    }

    fn from_session_message_chunk(chunk: aries_communicate::SessionMessageChunk) -> SessionUpdate {
        let text = match chunk.content {
            MultiTurnStreamItem::StreamAssistantItem(item) => match item {
                Item::Event(event) => match event {
                    StreamEvent::Text { text, .. } | StreamEvent::Reasoning { text, .. } => text,
                    StreamEvent::End { .. } => "\n".to_owned(),
                    _ => String::new(),
                },
                Item::Unknown(payload) => payload.value().to_string(),
            },
            MultiTurnStreamItem::ToolCall { tool_call } => {
                let (title, _) = parse_tool_call(&tool_call.function);
                format!("\n{title}\n")
            },
            // MultiTurnStreamItem::ToolExecutionCommitted { .. } => {},
            // MultiTurnStreamItem::ToolResult { .. } => {},
            // MultiTurnStreamItem::CompletionCall(_) => {},
            // MultiTurnStreamItem::ModelTurnRetried { .. } => {},
            // MultiTurnStreamItem::FinalResponse(_) => {},
            _ => String::new(),
        };
        let content = ContentBlock::Text(TextContent::new(text).annotations(None));

        SessionUpdate::SessionMessageChunk(SessionMessageChunk::new(chunk.message_id, content))
    }

    fn from_message(
        message: Message,
        calls: &mut HashMap<CallId, ToolFunction>,
    ) -> Vec<SessionUpdate> {
        match message {
            Message::System { content: _ } => vec![],
            Message::User { content } => content
                .into_iter()
                .flat_map(|message| Self::from_user_content(message, calls))
                .collect(),
            Message::Assistant(message) => message
                .content
                .into_iter()
                .flat_map(|message| Self::from_assistant_content(message, calls))
                .collect(),
        }
    }

    fn from_user_content(
        content: UserContent,
        calls: &mut HashMap<CallId, ToolFunction>,
    ) -> Vec<SessionUpdate> {
        let block = match content {
            UserContent::Text(text) => {
                ContentBlock::Text(TextContent::new(text.text).annotations(None))
            },
            UserContent::ToolResult(tool_result) => {
                let plan = Self::from_plan_result(&tool_result);
                let function = calls.remove(&tool_result.call);
                let mut updates = Self::from_tool_result(tool_result, function);
                updates.extend(plan);
                return updates;
            },
            UserContent::Image(image) => Self::from_image(image),
            UserContent::Audio(audio) => Self::from_audio(audio),
            UserContent::Video(video) => Self::from_video(video),
            UserContent::Document(document) => Self::from_document(document),
        };
        vec![SessionUpdate::UserMessageChunk(ContentChunk::new(block).message_id(None))]
    }

    fn from_assistant_content(
        content: AssistantContent,
        calls: &mut HashMap<CallId, ToolFunction>,
    ) -> Vec<SessionUpdate> {
        match content {
            AssistantContent::Text(text) => vec![SessionUpdate::AgentMessageChunk(
                ContentChunk::new(ContentBlock::Text(
                    TextContent::new(text.text).annotations(None),
                ))
                .message_id(None),
            )],
            AssistantContent::ToolCall(tool_call) => Self::from_tool_call(tool_call, calls),
            AssistantContent::Reasoning(reasoning) => vec![SessionUpdate::AgentThoughtChunk(
                ContentChunk::new(ContentBlock::Text(
                    TextContent::new(reasoning.text).annotations(None),
                ))
                .message_id(None),
            )],
            AssistantContent::Image(_) => vec![SessionUpdate::AgentMessageChunk(
                ContentChunk::new(ContentBlock::Text(
                    TextContent::new("[image]").annotations(None),
                ))
                .message_id(None),
            )],
            AssistantContent::Opaque(_) => vec![],
            _ => vec![],
        }
    }

    fn from_image(image: Image) -> ContentBlock {
        let mime_type = image.media_type.as_ref().map(MimeType::to_mime_type);
        match (image.data, mime_type) {
            (DocumentSourceKind::Base64(data), Some(mime_type)) => {
                ContentBlock::Image(ImageContent::new(data, mime_type).annotations(None).uri(None))
            },
            (DocumentSourceKind::Raw(bytes), Some(mime_type)) => ContentBlock::Image(
                ImageContent::new(STANDARD.encode(bytes), mime_type).annotations(None).uri(None),
            ),
            (DocumentSourceKind::Url(uri), mime_type) => ContentBlock::ResourceLink(
                ResourceLink::new("image", uri)
                    .annotations(None)
                    .description(None)
                    .mime_type(mime_type.map(str::to_owned))
                    .size(None)
                    .title(None),
            ),
            (DocumentSourceKind::FileId(id), _) => ContentBlock::Text(
                TextContent::new(format!("[image: provider file ID {id}]")).annotations(None),
            ),
            (DocumentSourceKind::Unknown, _) => ContentBlock::Text(
                TextContent::new("[image: source unavailable]").annotations(None),
            ),
            (DocumentSourceKind::Base64(data), None) => ContentBlock::Resource(
                EmbeddedResource::new(EmbeddedResourceResource::BlobResourceContents(
                    BlobResourceContents::new(data, "urn:aries:image").mime_type(None),
                ))
                .annotations(None),
            ),
            (DocumentSourceKind::Raw(bytes), None) => ContentBlock::Resource(
                EmbeddedResource::new(EmbeddedResourceResource::BlobResourceContents(
                    BlobResourceContents::new(STANDARD.encode(bytes), "urn:aries:image")
                        .mime_type(None),
                ))
                .annotations(None),
            ),
        }
    }

    fn from_audio(audio: Audio) -> ContentBlock {
        let mime_type = audio.media_type.as_ref().map(MimeType::to_mime_type);
        match (audio.data, mime_type) {
            (DocumentSourceKind::Base64(data), Some(mime_type)) => {
                ContentBlock::Audio(AudioContent::new(data, mime_type).annotations(None))
            },
            (DocumentSourceKind::Raw(bytes), Some(mime_type)) => ContentBlock::Audio(
                AudioContent::new(STANDARD.encode(bytes), mime_type).annotations(None),
            ),
            (DocumentSourceKind::Url(uri), mime_type) => ContentBlock::ResourceLink(
                ResourceLink::new("audio", uri)
                    .annotations(None)
                    .description(None)
                    .mime_type(mime_type.map(str::to_owned))
                    .size(None)
                    .title(None),
            ),
            (DocumentSourceKind::FileId(id), _) => ContentBlock::Text(
                TextContent::new(format!("[audio: provider file ID {id}]")).annotations(None),
            ),
            (DocumentSourceKind::Unknown, _) => ContentBlock::Text(
                TextContent::new("[audio: source unavailable]").annotations(None),
            ),
            (DocumentSourceKind::Base64(data), None) => ContentBlock::Resource(
                EmbeddedResource::new(EmbeddedResourceResource::BlobResourceContents(
                    BlobResourceContents::new(data, "urn:aries:audio").mime_type(None),
                ))
                .annotations(None),
            ),
            (DocumentSourceKind::Raw(bytes), None) => ContentBlock::Resource(
                EmbeddedResource::new(EmbeddedResourceResource::BlobResourceContents(
                    BlobResourceContents::new(STANDARD.encode(bytes), "urn:aries:audio")
                        .mime_type(None),
                ))
                .annotations(None),
            ),
        }
    }

    fn from_video(_video: Video) -> ContentBlock {
        ContentBlock::Text(TextContent::new("[video]").annotations(None))
    }

    fn from_document(document: DocumentContent) -> ContentBlock {
        let mime_type = document.media_type.as_ref().map(MimeType::to_mime_type);
        let source = match document.data {
            DocumentData::Text(text) => {
                return ContentBlock::Resource(
                    EmbeddedResource::new(EmbeddedResourceResource::TextResourceContents(
                        TextResourceContents::new(text, "urn:aries:document")
                            .mime_type(mime_type.map(str::to_owned)),
                    ))
                    .annotations(None),
                );
            },
            DocumentData::File(source) => source,
        };
        let data = match source {
            DocumentSourceKind::Base64(data) => data,
            DocumentSourceKind::Raw(bytes) => STANDARD.encode(bytes),
            DocumentSourceKind::Url(uri) => {
                return ContentBlock::ResourceLink(
                    ResourceLink::new("document", uri)
                        .annotations(None)
                        .description(None)
                        .mime_type(mime_type.map(str::to_owned))
                        .size(None)
                        .title(None),
                );
            },
            DocumentSourceKind::FileId(id) => {
                return ContentBlock::Text(
                    TextContent::new(format!("[document: provider file ID {id}]"))
                        .annotations(None),
                );
            },
            DocumentSourceKind::Unknown => {
                return ContentBlock::Text(
                    TextContent::new("[document: source unavailable]").annotations(None),
                );
            },
        };
        ContentBlock::Resource(
            EmbeddedResource::new(EmbeddedResourceResource::BlobResourceContents(
                BlobResourceContents::new(data, "urn:aries:document")
                    .mime_type(mime_type.map(str::to_owned)),
            ))
            .annotations(None),
        )
    }
}

impl IntoIterator for SessionUpdates {
    type Item = SessionUpdate;
    type IntoIter = std::vec::IntoIter<SessionUpdate>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

fn parse_tool_call(function: &ToolFunction) -> (String, Vec<ToolCallContent>) {
    let ToolFunction { name, arguments, invalid_arguments: _ } = function;
    let arguments = serde_json::Value::Object(arguments.clone());

    let default_title = format!("{name}: {arguments}");
    match name.as_str() {
        agent::NAME => serde_json::from_value::<agent::AgentArgs>(arguments)
            .map(|args| {
                (
                    args.title(),
                    vec![ToolCallContent::Content(Content::new(ContentBlock::Text(
                        TextContent::new(args.prompt).annotations(None),
                    )))],
                )
            })
            .unwrap_or_else(|_| (default_title, vec![])),
        bash::NAME => serde_json::from_value::<bash::BashArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| {
                (
                    default_title,
                    vec![ToolCallContent::Terminal(Terminal::new(
                        std::env::var("SHELL").unwrap_or_else(|_| "bash".to_owned()),
                    ))],
                )
            }),
        batch::NAME => serde_json::from_value::<batch::BatchArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        glob::NAME => serde_json::from_value::<glob::GlobArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        grep::NAME => serde_json::from_value::<grep::GrepArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        monitor::NAME => serde_json::from_value::<monitor::MonitorArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        read::NAME => serde_json::from_value::<read::ReadArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        edit::NAME => serde_json::from_value::<edit::EditArgs>(arguments)
            .map(|args| {
                (
                    args.title(),
                    vec![ToolCallContent::Diff(
                        Diff::new(args.file_path, args.new_text).old_text(args.old_text),
                    )],
                )
            })
            .unwrap_or_else(|_| (default_title, vec![])),
        multiedit::NAME => serde_json::from_value::<multiedit::MultiEditArgs>(arguments)
            .map(|args| {
                let title = args.title();
                let content = args
                    .edits
                    .into_iter()
                    .map(|e| {
                        ToolCallContent::Diff(
                            Diff::new(args.file_path.clone(), e.new_text).old_text(e.old_text),
                        )
                    })
                    .collect::<Vec<_>>();
                (title, content)
            })
            .unwrap_or_else(|_| (default_title, vec![])),
        write::NAME => serde_json::from_value::<write::WriteArgs>(arguments)
            .map(|args| {
                (
                    args.title(),
                    vec![ToolCallContent::Diff(
                        Diff::new(args.file_path, args.content).old_text(None),
                    )],
                )
            })
            .unwrap_or_else(|_| (default_title, vec![])),
        webfetch::NAME => serde_json::from_value::<webfetch::WebFetchArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        websearch::NAME => serde_json::from_value::<websearch::WebSearchArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        codesearch::NAME => serde_json::from_value::<codesearch::CodeSearchArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        skill::NAME => serde_json::from_value::<skill::SkillArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        task_output::NAME => serde_json::from_value::<task_output::TaskOutputArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        task_stop::NAME => serde_json::from_value::<task_stop::TaskStopArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        update_plan::NAME => serde_json::from_value::<update_plan::UpdatePlanArgs>(arguments)
            .map(|args| (args.title(), vec![]))
            .unwrap_or_else(|_| (default_title, vec![])),
        _ => (default_title, vec![]),
    }
}

fn tool_kind(tool_name: &str) -> ToolKind {
    match tool_name {
        glob::NAME | read::NAME | task_output::NAME => ToolKind::Read,
        edit::NAME | multiedit::NAME | write::NAME => ToolKind::Edit,
        grep::NAME | codesearch::NAME => ToolKind::Search,
        bash::NAME | batch::NAME | monitor::NAME | task_stop::NAME => ToolKind::Execute,
        webfetch::NAME | websearch::NAME => ToolKind::Fetch,
        agent::NAME | skill::NAME | update_plan::NAME => ToolKind::Think,
        _ => ToolKind::Other,
    }
}

fn locations(t: &ToolFunction) -> Vec<ToolCallLocation> {
    let arguments = serde_json::Value::Object(t.arguments.clone());

    match t.name.as_str() {
        read::NAME => {
            if let Ok(args) = serde_json::from_value::<read::ReadArgs>(arguments) {
                return vec![ToolCallLocation::new(args.location()).line(None)];
            }
        },
        write::NAME => {
            if let Ok(args) = serde_json::from_value::<write::WriteArgs>(arguments) {
                return vec![ToolCallLocation::new(args.location()).line(None)];
            }
        },
        edit::NAME => {
            if let Ok(args) = serde_json::from_value::<edit::EditArgs>(arguments) {
                return vec![ToolCallLocation::new(args.location()).line(None)];
            }
        },
        multiedit::NAME => {
            if let Ok(args) = serde_json::from_value::<multiedit::MultiEditArgs>(arguments) {
                return vec![ToolCallLocation::new(args.location()).line(None)];
            }
        },
        glob::NAME => {
            if let Ok(args) = serde_json::from_value::<glob::GlobArgs>(arguments)
                && let Some(base_dir) = args.base_dir
            {
                return vec![ToolCallLocation::new(base_dir).line(None)];
            }
        },
        _ => {},
    }

    vec![]
}
