use std::cell::OnceCell;
use std::fs::{FileType, Metadata};
use std::path::{Path, PathBuf};

use crate::tools::glob::driver::config::Config;
use crate::tools::glob::driver::filesystem::{starts_with_dash, strip_current_dir};

#[derive(Debug)]
enum DirEntryInner {
    Normal(ignore::DirEntry),

    BrokenSymlink { path: PathBuf, depth: Option<usize> },
}

#[derive(Debug)]
pub struct DirEntry {
    inner: DirEntryInner,
    metadata: OnceCell<Option<Metadata>>,
}

impl DirEntry {
    pub fn normal(entry: ignore::DirEntry) -> Self {
        Self { inner: DirEntryInner::Normal(entry), metadata: OnceCell::new() }
    }

    pub fn broken_symlink(path: PathBuf, depth: Option<usize>) -> Self {
        Self { inner: DirEntryInner::BrokenSymlink { path, depth }, metadata: OnceCell::new() }
    }

    pub fn path(&self) -> &Path {
        match &self.inner {
            DirEntryInner::Normal(entry) => entry.path(),
            DirEntryInner::BrokenSymlink { path, .. } => path.as_path(),
        }
    }

    pub fn stripped_path(&self, config: &Config) -> &Path {
        let path = self.path();
        let stripped = path.strip_prefix(&config.cwd).unwrap_or_else(|_| strip_current_dir(path));
        if stripped.as_os_str().is_empty() || starts_with_dash(stripped) { path } else { stripped }
    }

    pub fn into_stripped_path(self, config: &Config) -> PathBuf {
        self.stripped_path(config).to_path_buf()
    }

    pub fn file_type(&self) -> Option<FileType> {
        match &self.inner {
            DirEntryInner::Normal(entry) => entry.file_type(),
            DirEntryInner::BrokenSymlink { .. } => {
                self.metadata().map(|metadata| metadata.file_type())
            },
        }
    }

    pub fn metadata(&self) -> Option<&Metadata> {
        self.metadata
            .get_or_init(|| match &self.inner {
                DirEntryInner::Normal(entry) => entry.metadata().ok(),
                DirEntryInner::BrokenSymlink { path, .. } => path.symlink_metadata().ok(),
            })
            .as_ref()
    }

    pub fn depth(&self) -> Option<usize> {
        match &self.inner {
            DirEntryInner::Normal(entry) => Some(entry.depth()),
            DirEntryInner::BrokenSymlink { depth, .. } => *depth,
        }
    }
}

impl PartialEq for DirEntry {
    fn eq(&self, other: &Self) -> bool {
        self.path() == other.path()
    }
}

impl Eq for DirEntry {}

impl PartialOrd for DirEntry {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for DirEntry {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.path().cmp(other.path())
    }
}
