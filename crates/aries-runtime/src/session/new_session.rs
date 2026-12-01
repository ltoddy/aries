use std::path::PathBuf;
use std::sync::Arc;

use aries_communicate::Notifier;
use aries_extension::hook::HooksExecutor;
use aries_extension::hook::input::SessionStartSource;
use aries_extension::mcp::McpDefinition;
use aries_extension::{AgentExtensions, mcp};
use aries_init::{GlobalContext, ModelConfig, Setting};
use aries_persistence::{SessionRepository, SubagentRepository};
use rig::tool::server::ToolServer;
use toasty::Db;

use crate::context::compaction::ContextCompactor;
use crate::context::{ChatContext, ChatHistory};
use crate::memory::MemoryStore;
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

        let session_dir = gctx.root_dir().join(format!("session-{id}"));
        let transcript_dir = session_dir.join("transcripts");
        aries_logger::register(&id, &session_dir);
        tokio::try_join!(
            tokio::fs::create_dir_all(&session_dir),
            tokio::fs::create_dir_all(&transcript_dir),
        )
        .map_err(SessionError::io)?;

        let chat_history = ChatHistory::new(&session_dir);
        let chat_context = ChatContext::new(&session_dir).await;

        let settings = Settings::load(&session_dir).await.unwrap_or_default();
        settings.save(&session_dir).await.map_err(SessionError::settings)?;

        let mut extensions = AgentExtensions::new(&cwd, gctx.root_dir()).await;
        extensions.mcps.push(external_mcp_config);

        let model = crate::create_model(&config)?;
        let agent = extensions
            .agents
            .iter()
            .find(|agent| agent.frontmatter.name.eq_ignore_ascii_case(settings.agent()))
            .cloned()
            .ok_or_else(|| SessionError::agent_not_found(settings.agent()))?;

        let state = State::new(model, agent, settings, &cwd, session_dir, &id, &transcript_dir);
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
        .build(chat_history.clone(), chat_context.clone(), hook.clone())
        .await;
        let compactor =
            ContextCompactor::new(state.clone(), chat_context.clone(), Notifier::clone(&notifier));
        let memory_store =
            MemoryStore::new(gctx.memory_root_dir().join(aries_filesystem::path_to_slug(&cwd)))
                .await;

        let mut session_repo = SessionRepository::new(db.clone());
        session_repo
            .create(
                state.session_id(),
                state.cwd().display().to_string(),
                state.session_dir().display().to_string(),
                state.transcript_dir().display().to_string(),
            )
            .await
            .map_err(SessionError::db)?;

        let file_path = state.session_dir().join("system-prompt.md");
        let _ = tokio::fs::write(file_path, agent.preamble()).await;

        let mut session = Self {
            gctx,
            setting,
            config,
            agent,
            state,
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
            last_assistant_message: None,
            compactor,
            db,
        };

        session.fire_session_start(SessionStartSource::Startup).await;

        Ok(session)
    }
}
