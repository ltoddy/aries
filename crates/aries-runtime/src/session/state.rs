use std::path::Path;

use rig::completion::Effort;
use serde::{Deserialize, Serialize};

use crate::sandbox::SandboxMode;

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SessionState {
    sandbox_mode: SandboxMode,
    mode: String,
    thought_level: Effort,
}

impl SessionState {
    pub fn new(sandbox_mode: SandboxMode, mode: impl Into<String>, thought_level: Effort) -> Self {
        let mode = mode.into();

        Self { sandbox_mode, mode, thought_level }
    }

    pub async fn load(session_dir: impl AsRef<Path>) -> std::io::Result<Self> {
        let session_dir = session_dir.as_ref();
        let file_path = session_dir.join("session-state.json");

        let content = tokio::fs::read_to_string(file_path).await?;
        let state = serde_json::from_str::<Self>(&content)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e))?;

        Ok(state)
    }

    pub async fn save(&self, session_dir: impl AsRef<Path>) -> std::io::Result<()> {
        let session_dir = session_dir.as_ref();
        let file_path = session_dir.join("session-state.json");

        let content = serde_json::to_vec_pretty(self)
            .map_err(|err| std::io::Error::new(std::io::ErrorKind::Other, err))?;
        tokio::fs::write(file_path, content).await?;

        Ok(())
    }

    pub fn sandbox_mode(&self) -> SandboxMode {
        self.sandbox_mode
    }

    pub fn set_sandbox_mode(&mut self, mode: impl Into<SandboxMode>) {
        self.sandbox_mode = mode.into();
    }

    pub fn mode(&self) -> &str {
        &self.mode
    }

    pub fn set_mode(&mut self, mode: impl Into<String>) {
        self.mode = mode.into();
    }

    pub fn thought_level(&self) -> Effort {
        self.thought_level
    }

    pub fn set_thought_level(&mut self, level: Effort) {
        self.thought_level = level;
    }
}
