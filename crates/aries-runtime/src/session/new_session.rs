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
use rig::completion::Effort;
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
    pub async fn new_session(
        gctx: GlobalContext,
        cwd: impl Into<PathBuf>,
        config: ModelConfig,
        setting: Setting,
        db: Db,
        external_mcp_config: McpDefinition,
    ) -> Result<Self, SessionError> {
        let cwd = cwd.into();
        let id = nanoid::nanoid!();

        let session_dir = gctx.session_root_dir().join(format!("session-{id}"));
        let transcript_dir = session_dir.join("transcripts");

        let mut session_repo = SessionRepository::new(db.clone());
        session_repo
            .create(
                &id,
                cwd.display().to_string(),
                session_dir.display().to_string(),
                transcript_dir.display().to_string(),
            )
            .await
            .map_err(SessionError::db)?;

        tokio::try_join!(
            tokio::fs::create_dir_all(&session_dir),
            tokio::fs::create_dir_all(&transcript_dir),
        )
        .map_err(SessionError::io)?;

        let chat_history = ChatHistory::new(&session_dir);
        let chat_context = ChatContext::new(&session_dir).await;

        let effort = match config.effort.default_level.as_str() {
            "minimal" => Effort::Minimal,
            "low" => Effort::Low,
            "medium" => Effort::Medium,
            "high" => Effort::High,
            "xhigh" => Effort::XHigh,
            "max" => Effort::Max,
            _ => Effort::High,
        };
        let settings = Settings::new(effort);
        settings.save(&session_dir).await.map_err(SessionError::settings)?;

        let mut extensions = AgentExtensions::new(&cwd, gctx.root_dir()).await;
        extensions.mcps.push(external_mcp_config);

        let model = crate::create_model(&config)?;
        let name = settings.agent();
        let agent_definition =
            extensions.find_agent(name).ok_or_else(|| SessionError::agent_not_found(name))?;

        let state = State::new(
            model,
            config.context_window,
            settings,
            &cwd,
            session_dir,
            &id,
            &transcript_dir,
        );
        let (notifier, receiver) = Notifier::channel();

        let tool_server_handle = ToolServer::new().run();
        let mcp_clients = mcp::connect(&extensions.mcps, tool_server_handle.clone()).await;
        let hooks_executor = Arc::new(HooksExecutor::new(extensions.hooks.clone()));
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
        let memory_store =
            MemoryStore::new(gctx.memory_root_dir().join(normalized_path(&cwd))).await;

        let file_path = state.session_dir().join("system-prompt.md");
        let _ = tokio::fs::write(file_path, agent.preamble()).await;

        let mut session = Self {
            gctx,
            setting,
            config,
            agent,
            state,
            amount_prompts: 0,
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

        session.fire_session_start(SessionStartSource::Startup).await;

        Ok(session)
    }
}
