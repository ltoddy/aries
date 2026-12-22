use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct TempDir {
    path: PathBuf,
    keep: bool,
}

impl TempDir {
    pub fn create(parent: impl AsRef<Path>, prefix: impl AsRef<str>) -> Self {
        let parent = parent.as_ref();
        let prefix = prefix.as_ref();
        let pid = std::process::id();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);

        for attempt in 0..1000u32 {
            let path = parent.join(format!("{prefix}{pid}-{nanos}-{attempt}"));
            match fs::create_dir(&path) {
                Ok(()) => return Self { path, keep: false },
                Err(source) if source.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(source) => {
                    panic!("failed to create temporary directory `{}`: {source}", path.display())
                },
            }
        }

        panic!("failed to create a unique temporary directory under {}", parent.display());
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    #[cfg(target_os = "macos")]
    pub fn keep(mut self) -> PathBuf {
        self.keep = true;
        self.path.clone()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_dir_all(&self.path);
        }
    }
}
