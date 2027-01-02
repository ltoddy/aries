use std::path::{Path, PathBuf};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub struct GlobalContext {
    inner: Arc<Inner>,
}

#[derive(Debug)]
struct Inner {
    home_dir: PathBuf,
    root_dir: PathBuf,
    playground_dir: PathBuf,
    session_root_dir: PathBuf,
    memory_root_dir: PathBuf,
    current_dir: PathBuf,
}

impl Inner {
    async fn new() -> Self {
        let home_dir = std::env::home_dir().expect("failed to determine home directory");
        let current_dir = std::env::current_dir().expect("failed to determine current directory");

        let root_dir = home_dir.join(".local").join("share").join("aries-workspace");
        let playground_dir = root_dir.join("playground");
        let session_root_dir = root_dir.join("sessions");

        let (playground_dir_result, session_root_dir_result) = tokio::join!(
            tokio::fs::create_dir_all(&playground_dir),
            tokio::fs::create_dir_all(&session_root_dir)
        );
        playground_dir_result.expect("failed to create playground dir");
        session_root_dir_result.expect("failed to create session root directory");

        let memory_root_dir = root_dir.join("projects");

        Self { home_dir, root_dir, playground_dir, session_root_dir, memory_root_dir, current_dir }
    }
}

impl GlobalContext {
    pub async fn new() -> Self {
        Self { inner: Arc::new(Inner::new().await) }
    }

    pub fn home_dir(&self) -> &Path {
        &self.inner.home_dir
    }

    pub fn root_dir(&self) -> &Path {
        &self.inner.root_dir
    }

    pub fn playground_dir(&self) -> &Path {
        &self.inner.playground_dir
    }

    pub fn session_root_dir(&self) -> &Path {
        &self.inner.session_root_dir
    }

    pub fn memory_root_dir(&self) -> &Path {
        &self.inner.memory_root_dir
    }

    pub fn current_dir(&self) -> &Path {
        &self.inner.current_dir
    }
}
