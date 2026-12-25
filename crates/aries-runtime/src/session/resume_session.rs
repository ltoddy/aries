use std::path::PathBuf;
use std::sync::Arc;

use aries_communicate::Notifier;
use aries_extension::AgentExtensions;
use aries_extension::hook::HooksExecutor;
use aries_extension::hook::input::SessionStartSource;
use aries_extension::mcp::McpDefinition;
use aries_init::GlobalContext;
use aries_persistence::{SessionRepository, SubagentRepository};
use aries_settings::{ModelConfig, Setting};
use rig::completion::Message;
use rig::tool::server::ToolServer;
use toasty::Db;

use crate::context::compaction::ContextCompactor;
use crate::context::{ChatContext, ChatHistory};
use crate::mcp;
use crate::memory::{MemoryStore, normalized_path};
use crate::session::hook::SessionPromptHook;
use crate::session::{DEFAULT_AGENT_NAME, Session, SessionError};
use crate::settings::Settings;
use crate::state::State;

impl Session {
    pub async fn resume_session(
        id: impl Into<String>,
        gctx: GlobalContext,
        config: ModelConfig,
        setting: Setting,
        db: Db,
        external_mcp_config: McpDefinition,
    ) -> Result<Self, SessionError> {
        let id = id.into();

        let mut session_repo = SessionRepository::new(db.clone());
        let session = session_repo
            .find_last_by_session_id(&id)
            .await
            .map_err(SessionError::db)?
            .ok_or_else(|| SessionError::not_found(&id))?;
        let id = session.session_id;
        let cwd = PathBuf::from(session.cwd);
        let session_dir = gctx.session_root_dir().join(format!("session-{id}"));
        let transcript_dir = session_dir.join("transcripts");

        let settings = Settings::load(&session_dir).await.unwrap_or_default();

        let mut extensions = AgentExtensions::new(&cwd, gctx.root_dir()).await;
        extensions.mcps.push(external_mcp_config);

        let model = crate::create_model(&config)?;
        let name = settings.agent();
        let agent_definition =
            extensions.find_agent(name).ok_or_else(|| SessionError::agent_not_found(name))?;

        let chat_history = ChatHistory::new(&session_dir);
        let chat_context = ChatContext::new(&session_dir).await;

        let amount_prompts = chat_context
            .history()
            .await
            .iter()
            .filter(|m| matches!(m, Message::User { .. }))
            .count();

        aries_logger::register(&id, &session_dir);
        let (notifier, receiver) = Notifier::channel();
        let tool_server_handle = ToolServer::new().run();
        let mcp_clients = mcp::connect(&extensions.mcps, tool_server_handle.clone()).await;

        let memory_store =
            MemoryStore::new(gctx.memory_root_dir().join(normalized_path(&cwd))).await;
        let hooks_executor = Arc::new(HooksExecutor::new(extensions.hooks.clone()));

        let state = State::new(
            model,
            config.context_window,
            settings,
            &cwd,
            session_dir,
            &id,
            &transcript_dir,
        );
        let hook = SessionPromptHook::new(
            state.clone(),
            hooks_executor.clone(),
            &id,
            &cwd,
            &transcript_dir,
            DEFAULT_AGENT_NAME,
            Notifier::clone(&notifier),
        );
        let agent = crate::agent::Builder::new(
            state.clone(),
            extensions.clone(),
            tool_server_handle.clone(),
            gctx.clone(),
            Notifier::clone(&notifier),
            db.clone(),
        )
        .build(agent_definition, chat_history.clone(), chat_context.clone(), hook.clone())
        .await;

        let compactor =
            ContextCompactor::new(state.clone(), chat_context.clone(), Notifier::clone(&notifier));

        let mut session = Self {
            gctx,
            setting,
            config,
            agent,
            state,
            amount_prompts,
            chat_history,
            chat_context,
            session_repo,
            subagent_repo: SubagentRepository::new(db.clone()),
            tool_server_handle,
            notifier,
            receiver,
            hooks_executor,
            memory_store,
            hook,
            mcp_clients,
            extensions,
            compactor,
            db,
        };

        session.fire_session_start(SessionStartSource::Resume).await;
        Ok(session)
    }
}
