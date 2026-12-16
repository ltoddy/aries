mod agents;
mod archive_session;
mod close_session;
mod commands;
mod config;
mod delete_session;
mod error;
mod handle;
mod hook;
mod new_session;
mod prompt;
mod resume_session;
mod rewind_session;
mod session_status;
mod set_session_config_option;
mod set_session_mode;
mod set_session_title;

use std::io;
use std::sync::Arc;

use aries_communicate::{AgentEvent, Notifier};
use aries_extension::AgentExtensions;
use aries_extension::agent::AgentDefinition;
use aries_extension::hook::input::{SessionStartHookInput, SessionStartSource};
use aries_extension::hook::{HookDecision, HooksExecutor};
use aries_init::GlobalContext;
use aries_persistence::{SessionRepository, SubagentRepository};
use aries_settings::{ModelConfig, Setting};
use itertools::Itertools;
use rig::agent::PromptResponse;
use rig::completion::{Effort, Message};
use rig::message::UserContent;
use rig::tool::rmcp::McpConnection;
use rig::tool::server::ToolServerHandle;
use toasty::Db;
use tokio::sync::mpsc::UnboundedReceiver;

pub use self::commands::BUILTIN_COMMANDS;
pub use self::config::{ParseSessionConfigError, SessionConfig};
pub use self::error::SessionError;
pub use self::handle::{SessionHandle, SessionSnapshot};
use self::hook::SessionPromptHook;
pub use self::session_status::SessionStatus;
use crate::agent::AriesAgent;
use crate::context::compaction::ContextCompactor;
use crate::context::{ChatContext, ChatHistory};
use crate::memory::MemoryStore;
use crate::sandbox::SandboxMode;
pub use crate::settings::DEFAULT_AGENT_NAME;
use crate::state::State;

pub enum PromptOutcome {
    Completed(Box<PromptResponse>),
    Cancelled(String),
}

struct Session {
    gctx: GlobalContext,
    setting: Setting,
    config: ModelConfig,
    agent: AriesAgent,

    state: State,

    chat_history: ChatHistory,
    chat_context: ChatContext,

    session_repo: SessionRepository,
    subagent_repo: SubagentRepository,

    tool_server_handle: ToolServerHandle,
    receiver: UnboundedReceiver<AgentEvent>,
    notifier: Notifier,
    db: Db,

    compactor: ContextCompactor,
    hooks_executor: Arc<HooksExecutor>,
    memory_store: MemoryStore,
    hook: SessionPromptHook,

    #[allow(dead_code)]
    mcp_clients: Vec<McpConnection>,
    extensions: AgentExtensions,

    last_assistant_message: Option<String>,
}

impl Session {
    pub fn sandbox_mode(&self) -> SandboxMode {
        self.state.sandbox_mode()
    }

    pub fn mode(&self) -> String {
        self.state.agent()
    }

    pub fn thought_level(&self) -> Effort {
        self.state.effort()
    }

    pub fn setting(&self) -> &Setting {
        &self.setting
    }

    pub fn agents(&self) -> &[AgentDefinition] {
        &self.extensions.agents
    }

    pub async fn context(&self) -> Vec<Message> {
        self.chat_context.history().await
    }

    pub async fn history(&self) -> io::Result<Vec<Message>> {
        self.chat_history.messages().await
    }

    pub async fn overwrite_context(&self, messages: impl IntoIterator<Item = Message>) {
        self.chat_context.overwrite(messages).await;
    }

    pub fn list_available_commands(&self) -> Vec<aries_extension::AvailableCommand> {
        self.extensions.available_commands()
    }

    async fn fire_session_start(&mut self, source: SessionStartSource) {
        let model = self.state.model();
        let input = SessionStartHookInput::new(
            self.state.session_id(),
            self.state.cwd(),
            source,
            model.id().unwrap_or_default(),
        );
        if let HookDecision::Continue { contexts } =
            self.hooks_executor.fire_session_start(input).await
        {
            self.chat_context.append(&system_reminders(contexts)).await;
        }
    }
}

fn system_reminders<Item: AsRef<str>>(contents: impl IntoIterator<Item = Item>) -> Vec<Message> {
    let mut messages = Vec::new();
    for content in contents {
        messages.push(system_reminder(content));
    }
    messages
}

fn system_reminder(content: impl AsRef<str>) -> Message {
    let content = content.as_ref();

    Message::user(["<system-reminder>", content, "</system-reminder>"].join("\n"))
}

fn message_to_simple_text(message: &Message) -> String {
    match message {
        Message::User { content } => content
            .iter()
            .filter_map(|chunk| match chunk {
                UserContent::Text(t) => Some(t.text()),
                _ => None,
            })
            .join(""),
        _ => String::new(),
    }
}
