use std::path::{Path, PathBuf};

use ignore::DirEntry;

#[derive(Clone)]
pub struct HaystackBuilder {
    strip_prefix: Option<PathBuf>,
    strip_dot_prefix: bool,
}

impl HaystackBuilder {
    pub fn new() -> Self {
        Self { strip_prefix: None, strip_dot_prefix: false }
    }

    pub fn strip_prefix(&mut self, prefix: impl Into<PathBuf>) -> &mut Self {
        self.strip_prefix = Some(prefix.into());
        self
    }

    pub fn strip_dot_prefix(&mut self, yes: bool) -> &mut Self {
        self.strip_dot_prefix = yes;
        self
    }

    pub fn build_from_result(
        &self,
        result: Result<DirEntry, ignore::Error>,
    ) -> Result<Option<Haystack>, ignore::Error> {
        let dent = result?;
        if let Some(err) = dent.error() {
            return Err(err.clone());
        }
        Ok(self.build(dent))
    }

    pub fn build(&self, dent: DirEntry) -> Option<Haystack> {
        let haystack = Haystack {
            dent,
            strip_prefix: self.strip_prefix.clone(),
            strip_dot_prefix: self.strip_dot_prefix,
        };
        if haystack.is_explicit() || haystack.is_file() {
            return Some(haystack);
        }
        None
    }
}

impl Default for HaystackBuilder {
    fn default() -> Self {
        Self::new()
    }
}

pub struct Haystack {
    dent: DirEntry,
    strip_prefix: Option<PathBuf>,
    strip_dot_prefix: bool,
}

impl Haystack {
    pub fn path(&self) -> &Path {
        let path = match self.strip_prefix.as_deref() {
            Some(prefix) => self.dent.path().strip_prefix(prefix).unwrap_or(self.dent.path()),
            None => self.dent.path(),
        };
        if self.strip_dot_prefix && path.starts_with("./") {
            return path.strip_prefix("./").unwrap_or(path);
        }
        path
    }

    pub fn is_explicit(&self) -> bool {
        self.dent.depth() == 0 && !self.is_dir()
    }

    fn is_dir(&self) -> bool {
        let Some(file_type) = self.dent.file_type() else {
            return false;
        };
        if file_type.is_dir() {
            return true;
        }
        self.dent.path_is_symlink() && self.dent.path().is_dir()
    }

    pub fn is_file(&self) -> bool {
        self.dent.file_type().is_some_and(|kind| kind.is_file())
    }

    pub fn metadata(&self) -> Option<std::fs::Metadata> {
        self.dent.metadata().ok()
    }
}
