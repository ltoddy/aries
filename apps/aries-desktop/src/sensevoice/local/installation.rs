use std::path::{Path, PathBuf};

use gpui_kit::{App, Global, Task};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::sensevoice::local::model;

mod monitor;

pub enum Status {
    Checking,
    Missing,
    Downloading(u8),
    Ready(PathBuf),
    Failed(Box<dyn std::error::Error + Send + Sync>),
}

pub struct Installation {
    root_dir: PathBuf,
    runtime: Handle,
    status: Status,
    _monitor: Option<Task<()>>,
}

impl Global for Installation {}

impl Installation {
    pub fn init(root: impl Into<PathBuf>, runtime: Handle, cx: &mut App) {
        let root = root.into();
        cx.set_global(Self::new(root.clone(), runtime));
        let check = cx.global::<Self>().runtime.spawn(model::installed(root));
        cx.spawn(async move |cx| {
            let status = match check.await {
                Ok(Ok(Some(path))) => Status::Ready(path),
                Ok(Ok(None)) => Status::Missing,
                Ok(Err(error)) => Status::Failed(Box::new(error)),
                Err(error) => Status::Failed(Box::new(error)),
            };
            cx.update(|cx| Self::set_status(status, cx));
        })
        .detach();
    }

    fn new(root_dir: impl Into<PathBuf>, runtime: Handle) -> Self {
        Self { root_dir: root_dir.into(), runtime, status: Status::Checking, _monitor: None }
    }

    fn set_status(status: Status, cx: &mut App) {
        let monitor = match &status {
            Status::Ready(path) => Some(Self::monitor(path, cx)),
            _ => None,
        };
        let install = cx.global_mut::<Self>();
        install.status = status;
        install._monitor = monitor;
    }

    fn monitor(path: impl AsRef<Path>, cx: &mut App) -> Task<()> {
        let path = path.as_ref();
        let path = path.to_owned();
        let deletion = cx.background_executor().spawn(monitor::until_missing(path.clone()));
        cx.spawn(async move |cx| match deletion.await {
            Ok(()) => cx.update(|cx| {
                if matches!(cx.global::<Self>().status(), Status::Ready(current) if *current == path) {
                    cx.global_mut::<Self>().status = Status::Missing;
                }
            }),
            Err(error) => {
                tracing::warn!(path = %path.display(), %error, "could not watch SenseVoice model");
            },
        })
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    pub fn download(cx: &mut App) {
        let install = cx.global_mut::<Self>();
        if !matches!(install.status, Status::Missing | Status::Failed(_)) {
            return;
        }
        install.status = Status::Downloading(0);
        let (progress, mut updates) = watch::channel(0u8);
        let job = install.runtime.spawn(model::download(install.root_dir.clone(), progress));
        cx.spawn(async move |cx| {
            while updates.changed().await.is_ok() {
                let percent = *updates.borrow_and_update();
                cx.update(|cx| cx.global_mut::<Self>().status = Status::Downloading(percent));
            }
            let status = match job.await {
                Ok(Ok(path)) => Status::Ready(path),
                Ok(Err(error)) => Status::Failed(Box::new(error)),
                Err(error) => Status::Failed(Box::new(error)),
            };
            cx.update(|cx| Self::set_status(status, cx));
        })
        .detach();
    }
}
