use std::path::PathBuf;
use std::sync::Arc;

use parking_lot::RwLock;
use rig::Model;
use rig::completion::Effort;
use rig::providers::openai::wire::OpenAiWire;

use crate::sandbox::SandboxMode;
use crate::settings::Settings;

#[derive(Clone, Debug)]
pub struct State {
    inner: Arc<RwLock<Inner>>,
}

#[derive(Debug)]
struct Inner {
    settings: Settings,
    turns: MaxTurn,
    model: Model<OpenAiWire>,
    context_window: u64,
    cwd: PathBuf,
    session_dir: PathBuf,
    session_id: String,
    transcript_dir: PathBuf,
}

impl Inner {
    fn new(
        model: Model<OpenAiWire>,
        context_window: u64,
        settings: Settings,
        cwd: impl Into<PathBuf>,
        session_dir: impl Into<PathBuf>,
        session_id: impl Into<String>,
        transcript_dir: impl Into<PathBuf>,
    ) -> Self {
        let cwd = cwd.into();
        let session_dir = session_dir.into();
        let session_id = session_id.into();
        let transcript_dir = transcript_dir.into();

        Self {
            settings,
            turns: MaxTurn::default(),
            model,
            context_window,
            cwd,
            session_dir,
            session_id,
            transcript_dir,
        }
    }
}

impl State {
    pub fn new(
        model: Model<OpenAiWire>,
        context_window: u64,
        settings: Settings,
        cwd: impl Into<PathBuf>,
        session_dir: impl Into<PathBuf>,
        session_id: impl Into<String>,
        transcript_dir: impl Into<PathBuf>,
    ) -> Self {
        let inner = Inner::new(
            model,
            context_window,
            settings,
            cwd,
            session_dir,
            session_id,
            transcript_dir,
        );
        Self { inner: Arc::new(RwLock::new(inner)) }
    }

    pub fn agent(&self) -> String {
        self.inner.read().settings.agent().to_owned()
    }

    pub fn settings(&self) -> Settings {
        self.inner.read().settings.clone()
    }

    pub fn effort(&self) -> Effort {
        self.inner.read().settings.effort()
    }

    pub fn turns(&self) -> MaxTurn {
        self.inner.read().turns
    }

    pub fn model(&self) -> Model<OpenAiWire> {
        self.inner.read().model.clone()
    }

    pub fn context_window(&self) -> u64 {
        self.inner.read().context_window
    }

    pub fn cwd(&self) -> PathBuf {
        self.inner.read().cwd.clone()
    }

    pub fn session_dir(&self) -> PathBuf {
        self.inner.read().session_dir.clone()
    }

    pub fn session_id(&self) -> String {
        self.inner.read().session_id.clone()
    }

    pub fn transcript_dir(&self) -> PathBuf {
        self.inner.read().transcript_dir.clone()
    }

    pub fn sandbox_mode(&self) -> SandboxMode {
        self.inner.read().settings.sandbox_mode()
    }

    pub fn set_agent(&self, name: &str) {
        self.inner.write().settings.set_agent(name);
    }

    pub fn set_effort(&self, effort: Effort) {
        self.inner.write().settings.set_effort(effort);
    }

    pub fn set_turns(&self, turns: MaxTurn) {
        self.inner.write().turns = turns;
    }

    pub fn set_model(&self, model: Model<OpenAiWire>, context_window: u64) {
        let mut inner = self.inner.write();
        inner.model = model;
        inner.context_window = context_window;
    }

    pub fn set_cwd(&self, cwd: impl Into<PathBuf>) {
        let cwd = cwd.into();
        self.inner.write().cwd = cwd;
    }

    pub fn set_sandbox_mode(&self, sandbox_mode: SandboxMode) {
        self.inner.write().settings.set_sandbox_mode(sandbox_mode);
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum MaxTurn {
    Turns100,
    Turns200,
    #[default]
    Turns400,
    Turns800,
}

impl MaxTurn {
    pub fn as_usize(self) -> usize {
        match self {
            MaxTurn::Turns100 => 100,
            MaxTurn::Turns200 => 200,
            MaxTurn::Turns400 => 400,
            MaxTurn::Turns800 => 800,
        }
    }
}
