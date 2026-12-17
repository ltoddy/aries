use std::str::FromStr;

use aries_communicate::Notifier;
use aries_settings::SettingLoader;
use rig::completion::Effort;

use crate::sandbox::SandboxMode;
use crate::session::{Session, SessionConfig, SessionError};

impl Session {
    pub async fn set_session_config_option(
        &mut self,
        config_id: impl AsRef<str>,
        value: impl AsRef<str>,
    ) -> Result<(), SessionError> {
        let config_id = config_id.as_ref();
        let value = value.as_ref();
        let config = SessionConfig::from_str(config_id).map_err(SessionError::parse_config)?;

        match config {
            SessionConfig::Mode => self.set_session_mode(value).await?,
            SessionConfig::Model => self.set_session_model(value).await?,
            SessionConfig::ThoughtLevel => self.set_session_thought_level(value).await?,
            SessionConfig::SandboxMode => self.set_session_sandbox_mode(value).await?,
        };

        Ok(())
    }

    async fn set_session_model(&mut self, key: impl AsRef<str>) -> Result<(), SessionError> {
        let key = key.as_ref();
        let selected = self
            .setting
            .models()
            .find(|config| config.unique_key() == key)
            .ok_or_else(|| SessionError::invalid_model_key(key))?;
        let mut setting = self.setting.clone();
        let config =
            setting.activate(&selected.provider, &selected.model).map_err(SessionError::setting)?;
        let model = crate::create_model(&config)?;

        let loader = SettingLoader::new(self.gctx.root_dir());
        loader.save(&setting).await.map_err(SessionError::setting)?;

        self.setting = setting;
        self.state.set_model(model.clone(), config.context_window);
        self.agent.set_model(model.clone());

        self.config = config;
        self.compactor.set_model(model);

        Ok(())
    }

    async fn set_session_thought_level(
        &mut self,
        level: impl AsRef<str>,
    ) -> Result<(), SessionError> {
        let level = level.as_ref();
        let effort = match level {
            "minimal" => Effort::Minimal,
            "low" => Effort::Low,
            "medium" => Effort::Medium,
            "high" => Effort::High,
            "xhigh" => Effort::XHigh,
            "max" => Effort::Max,
            _ => return Err(SessionError::invalid_thought_level(level)),
        };

        let mut settings = self.state.settings();
        let name = settings.agent();
        let agent_definition =
            self.extensions.find_agent(name).ok_or_else(|| SessionError::agent_not_found(name))?;
        settings.set_effort(effort);
        settings.save(self.state.session_dir()).await.map_err(SessionError::settings)?;
        self.state.set_effort(effort);

        let agent = crate::agent::Builder::new(
            self.state.clone(),
            self.extensions.clone(),
            self.tool_server_handle.clone(),
            self.gctx.clone(),
            Notifier::clone(&self.notifier),
            self.db.clone(),
        )
        .build(
            agent_definition,
            self.chat_history.clone(),
            self.chat_context.clone(),
            self.hook.clone(),
        )
        .await;
        self.agent = agent;

        Ok(())
    }

    async fn set_session_sandbox_mode(
        &mut self,
        mode: impl AsRef<str>,
    ) -> Result<(), SessionError> {
        let mode = mode.as_ref();
        let mode = mode.parse::<SandboxMode>().map_err(SessionError::parse_sandbox_mode)?;

        let mut settings = self.state.settings();
        settings.set_sandbox_mode(mode);
        settings.save(self.state.session_dir()).await.map_err(SessionError::settings)?;
        self.state.set_sandbox_mode(mode);

        let preamble = self.agent.preamble();
        let file_path = self.state.session_dir().join("system-prompt.md");
        let _ = tokio::fs::write(file_path, preamble).await;

        Ok(())
    }
}
