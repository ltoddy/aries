use std::io;
use std::path::Path;
use std::time::Duration;

use async_channel::Sender;
use notify::{Config, PollWatcher, RecommendedWatcher, RecursiveMode, Watcher};

const FALLBACK_INTERVAL: Duration = Duration::from_secs(2);

pub async fn until_missing(path: impl AsRef<Path>) -> notify::Result<()> {
    let path = path.as_ref();
    let (changes, updates) = async_channel::bounded(1);
    let _watcher: Box<dyn Watcher + Send> = match watch(path, changes.clone()) {
        Ok(watcher) => Box::new(watcher),
        Err(error) => {
            if missing(path)? {
                return Ok(());
            }
            tracing::warn!(path = %path.display(), %error, "using polling for SenseVoice model watch");
            let config = Config::default().with_poll_interval(FALLBACK_INTERVAL);
            let mut watcher = PollWatcher::new(handler(path, changes), config)?;
            let result = watcher.watch(path, RecursiveMode::NonRecursive);
            if missing(path)? {
                return Ok(());
            }
            result?;
            Box::new(watcher)
        },
    };
    if missing(path)? {
        return Ok(());
    }
    while updates.recv().await.is_ok() {
        if missing(path)? {
            return Ok(());
        }
    }
    Err(notify::Error::generic("SenseVoice model watcher stopped"))
}

fn watch(path: impl AsRef<Path>, changes: Sender<()>) -> notify::Result<RecommendedWatcher> {
    let path = path.as_ref();
    let directory = path.parent().ok_or_else(notify::Error::path_not_found)?;
    let mut watcher = notify::recommended_watcher(handler(path, changes))?;
    watcher.watch(directory, RecursiveMode::NonRecursive)?;
    if let Some(parent) = directory.parent() {
        watcher.watch(parent, RecursiveMode::NonRecursive)?;
    }
    Ok(watcher)
}

fn handler(
    path: impl AsRef<Path>,
    changes: Sender<()>,
) -> impl FnMut(notify::Result<notify::Event>) + Send + 'static {
    let path = path.as_ref();
    let target = path.to_owned();
    move |event| {
        match event {
            Ok(event)
                if !event.need_rescan()
                    && (event.kind.is_access()
                        || (!event.paths.is_empty()
                            && !event.paths.iter().any(|changed| target.starts_with(changed)))) =>
            {
                return;
            },
            Err(error) => {
                tracing::warn!(path = %target.display(), %error, "SenseVoice filesystem watch failed")
            },
            _ => {},
        }
        let _ = changes.try_send(());
    }
}

fn missing(path: impl AsRef<Path>) -> notify::Result<bool> {
    let path = path.as_ref();
    match path.metadata() {
        Ok(metadata) => Ok(!metadata.is_file()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(true),
        Err(error) => Err(notify::Error::io(error).add_path(path.to_owned())),
    }
}
