use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::SystemTime;

use parking_lot::Mutex;

use crate::tools::grep::{GrepOutput, OutputMode};

pub struct Collector {
    mode: OutputMode,
    max_results: usize,
    truncated: AtomicBool,
    lines: Mutex<Vec<String>>,
    files: Mutex<BinaryHeap<Reverse<(SystemTime, PathBuf)>>>,
}

impl Collector {
    pub fn new(mode: OutputMode, max_results: usize) -> Self {
        Self {
            mode,
            max_results,
            truncated: AtomicBool::new(false),
            lines: Mutex::new(Vec::new()),
            files: Mutex::new(BinaryHeap::new()),
        }
    }

    pub fn truncated(&self) -> bool {
        self.truncated.load(Ordering::Relaxed)
    }

    pub fn push_text(&self, text: &str) {
        let mut lines = self.lines.lock();
        if self.max_results != 0 && lines.len() >= self.max_results {
            self.truncated.store(true, Ordering::Relaxed);
            return;
        }
        lines.extend(text.lines().map(str::to_owned));
        if self.max_results != 0 && lines.len() > self.max_results {
            lines.truncate(self.max_results);
            self.truncated.store(true, Ordering::Relaxed);
        }
    }

    pub fn push_path(&self, path: PathBuf, modified: SystemTime) {
        let entry = Reverse((modified, path));
        let mut files = self.files.lock();
        if self.max_results == 0 || files.len() < self.max_results {
            files.push(entry);
            return;
        }
        self.truncated.store(true, Ordering::Relaxed);
        if let Some(mut oldest) = files.peek_mut()
            && entry < *oldest
        {
            *oldest = entry;
        }
    }

    pub fn finish(self) -> GrepOutput {
        let matches = match self.mode {
            OutputMode::Content | OutputMode::Count => self.lines.into_inner(),
            OutputMode::FilesWithMatches => self
                .files
                .into_inner()
                .into_sorted_vec()
                .into_iter()
                .map(|Reverse((_, path))| path.display().to_string())
                .collect(),
        };
        GrepOutput::new(matches, self.truncated.into_inner())
    }
}
