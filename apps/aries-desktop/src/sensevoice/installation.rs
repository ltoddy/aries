use std::path::{Path, PathBuf};

use gpui_kit::{App, Global, SharedString};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::sensevoice::model;

pub enum Status {
    Checking,
    Missing,
    Downloading(u8),
    Ready(PathBuf),
    Failed(SharedString),
}

pub struct Installation {
    root_dir: PathBuf,
    runtime: Handle,
    status: Status,
}

impl Global for Installation {}

impl Installation {
    pub fn init(root: &Path, runtime: &Handle, cx: &mut App) {
        cx.set_global(Self {
            root_dir: root.to_owned(),
            runtime: runtime.clone(),
            status: Status::Checking,
        });
        let check = runtime.spawn(model::installed(root.to_owned()));
        cx.spawn(async move |cx| {
            let status = match check.await {
                Ok(Ok(Some(path))) => Status::Ready(path),
                Ok(Ok(None)) => Status::Missing,
                Ok(Err(error)) => Status::Failed(error.to_string().into()),
                Err(error) => Status::Failed(error.to_string().into()),
            };
            cx.update(|cx| cx.global_mut::<Self>().status = status);
        })
        .detach();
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
                Ok(Err(error)) => Status::Failed(error.to_string().into()),
                Err(error) => Status::Failed(error.to_string().into()),
            };
            cx.update(|cx| cx.global_mut::<Self>().status = status);
        })
        .detach();
    }
}
