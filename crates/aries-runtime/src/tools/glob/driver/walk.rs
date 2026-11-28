use std::borrow::Cow;
use std::ffi::OsStr;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{mem, thread};

use crossbeam_channel::{Receiver, SendError, Sender, bounded};
use ignore::{WalkBuilder, WalkParallel, WalkState};
use parking_lot::{Mutex, MutexGuard};

use crate::tools::glob::driver::config::Config;
use crate::tools::glob::driver::dir_entry::DirEntry;
use crate::tools::glob::driver::patterns::Patterns;

#[derive(Clone)]
pub struct Batch {
    items: Arc<Mutex<Option<Vec<DirEntry>>>>,
}

impl Batch {
    pub fn new() -> Self {
        Self { items: Arc::new(Mutex::new(Some(Vec::new()))) }
    }

    fn lock(&self) -> MutexGuard<'_, Option<Vec<DirEntry>>> {
        self.items.lock()
    }
}

impl IntoIterator for Batch {
    type Item = DirEntry;
    type IntoIter = std::vec::IntoIter<DirEntry>;

    fn into_iter(self) -> Self::IntoIter {
        self.lock().take().unwrap_or_default().into_iter()
    }
}

pub struct BatchSender {
    batch: Batch,
    tx: Sender<Batch>,
    limit: usize,
}

impl BatchSender {
    pub fn new(tx: Sender<Batch>, limit: usize) -> Self {
        Self { batch: Batch::new(), tx, limit }
    }

    pub fn send(&mut self, entry: DirEntry) -> Result<(), SendError<()>> {
        let mut batch = self.batch.lock();

        if self.needs_flush(batch.as_ref()) {
            drop(batch);
            self.batch = Batch::new();
            batch = self.batch.lock();
        }

        let Some(items) = batch.as_mut() else {
            return Err(SendError(()));
        };
        items.push(entry);

        if items.len() == 1 {
            self.tx.send(self.batch.clone()).map_err(|_| SendError(()))?;
        }

        Ok(())
    }

    fn needs_flush(&self, batch: Option<&Vec<DirEntry>>) -> bool {
        match batch {
            Some(items) => items.len() >= self.limit,
            None => true,
        }
    }
}

pub struct WorkerState<'a> {
    patterns: Patterns,
    config: &'a Config,
    quit_flag: Arc<AtomicBool>,
}

impl<'a> WorkerState<'a> {
    pub fn new(patterns: Patterns, config: &'a Config) -> Self {
        Self { patterns, config, quit_flag: Arc::new(AtomicBool::new(false)) }
    }

    pub fn scan(&self, paths: &[PathBuf]) -> (Vec<DirEntry>, bool) {
        let walker = self.build_walker(paths);
        let (tx, rx) = bounded(2 * self.config.threads);

        thread::scope(|scope| {
            let receiver = scope.spawn(|| self.receive(rx));

            self.spawn_senders(walker, tx);

            receiver.join().unwrap()
        })
    }

    fn build_walker(&self, paths: &[PathBuf]) -> WalkParallel {
        let first_path = &paths[0];
        let config = self.config;

        let mut builder = WalkBuilder::new(first_path);
        builder
            .hidden(config.ignore_hidden)
            .ignore(config.read_fdignore)
            .parents(config.read_parent_ignore && (config.read_fdignore || config.read_vcsignore))
            .git_ignore(config.read_vcsignore)
            .git_global(config.read_vcsignore)
            .git_exclude(config.read_vcsignore);

        if config.read_fdignore {
            builder.add_custom_ignore_filename(".fdignore");
        }

        for path in &paths[1..] {
            builder.add(path);
        }

        builder.threads(config.threads).build_parallel()
    }

    fn receive(&self, rx: Receiver<Batch>) -> (Vec<DirEntry>, bool) {
        let mut entries = Vec::new();

        for batch in rx {
            for entry in batch {
                entries.push(entry);

                if let Some(max_results) = self.config.max_results
                    && entries.len() >= max_results
                {
                    self.quit_flag.store(true, Ordering::Relaxed);
                    entries.sort();

                    return (entries, true);
                }
            }
        }

        entries.sort();
        (entries, false)
    }

    fn spawn_senders(&self, walker: WalkParallel, tx: Sender<Batch>) {
        walker.run(|| {
            let patterns = &self.patterns;
            let config = self.config;
            let quit_flag = self.quit_flag.as_ref();
            let mut tx = BatchSender::new(tx.clone(), 0x100);

            Box::new(move |entry| {
                if quit_flag.load(Ordering::Relaxed) {
                    return WalkState::Quit;
                }

                let entry = match entry {
                    Ok(entry) => DirEntry::normal(entry),
                    Err(err) => match broken_symlink_from_err(err) {
                        Ok(entry) => entry,
                        Err(_) => return WalkState::Continue,
                    },
                };

                if entry.depth() == Some(0) {
                    return WalkState::Continue;
                }

                let entry_path = entry.path();
                let search_str = search_str_for_entry(entry_path, config.full_path_base.as_deref());

                if !patterns.matches_path(&search_str) {
                    return WalkState::Continue;
                }

                if !entry.file_type().is_some_and(|file_type| file_type.is_file()) {
                    return WalkState::Continue;
                }

                if tx.send(entry).is_err() {
                    return WalkState::Quit;
                }

                WalkState::Continue
            })
        });
    }
}

pub fn scan(paths: &[PathBuf], patterns: Patterns, config: &Config) -> (Vec<DirEntry>, bool) {
    WorkerState::new(patterns, config).scan(paths)
}

fn broken_symlink_from_err(mut err: ignore::Error) -> Result<DirEntry, ignore::Error> {
    use ignore::Error::*;

    let mut depth = None;
    let mut path = None;
    let mut current = &mut err;

    loop {
        match current {
            WithPath { err, path: current_path } => {
                path = Some(current_path);
                current = err;
            },
            WithDepth { err, depth: current_depth } => {
                depth = Some(*current_depth);
                current = err;
            },
            Io(io_err) if io_err.kind() == std::io::ErrorKind::NotFound => {
                if let Some(path) = path
                    && path
                        .symlink_metadata()
                        .ok()
                        .is_some_and(|metadata| metadata.file_type().is_symlink())
                {
                    return Ok(DirEntry::broken_symlink(mem::take(path), depth));
                }

                return Err(err);
            },
            _ => return Err(err),
        }
    }
}

fn search_str_for_entry<'a>(
    entry_path: &'a std::path::Path,
    full_path_base: Option<&std::path::Path>,
) -> Cow<'a, OsStr> {
    if let Some(cwd) = full_path_base {
        if entry_path.is_absolute() {
            return Cow::Borrowed(entry_path.as_os_str());
        }

        let path = entry_path.strip_prefix(".").unwrap_or(entry_path);
        Cow::Owned(cwd.join(path).into())
    } else {
        match entry_path.file_name() {
            Some(filename) => Cow::Borrowed(filename),
            None => Cow::Borrowed(entry_path.as_os_str()),
        }
    }
}
