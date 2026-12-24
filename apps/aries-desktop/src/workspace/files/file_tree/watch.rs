use gpui_kit::{AppContext, Context};

use crate::error;
use crate::i18n::tools as text;
use crate::workspace::files::file_tree::{FileTree, TREE_WATCH_DELAY};
use crate::workspace::git::{GitWatch, WatchError};

impl FileTree {
    pub fn start_watch(&mut self, cx: &mut Context<Self>) {
        self.watch_task = None;
        self.watch_error = None;
        let root = self.root.clone();
        self.watch_task = Some(cx.spawn(async move |this, cx| {
            let (sender, receiver) = async_channel::bounded(1);
            let executor = cx.background_executor().clone();
            let (root, watcher) = cx
                .background_spawn(async move {
                    let watcher = GitWatch::start(&root, sender, executor);
                    (root, watcher)
                })
                .await;
            let watcher = match watcher {
                Ok(watcher) => watcher,
                Err(error) => {
                    let _ = this.update(cx, |this, cx| {
                        if this.root == root {
                            this.report_watch_error(error, cx);
                        }
                    });
                    return;
                },
            };
            if !this
                .update(cx, |this, cx| {
                    if this.root != root {
                        return false;
                    }
                    this.load(cx);
                    true
                })
                .is_ok_and(|current| current)
            {
                return;
            }
            while receiver.recv().await.is_ok() {
                cx.background_executor().timer(TREE_WATCH_DELAY).await;
                while receiver.try_recv().is_ok() {}
                let (error, poisoned) = match watcher.take_error() {
                    Ok(error) => (error, false),
                    Err(error) => (Some(error), true),
                };
                let changed = watcher.take_paths();
                if !this
                    .update(cx, |this, cx| {
                        if this.root != root {
                            return false;
                        }
                        this.refresh_paths(&changed, cx);
                        if let Some(error) = error {
                            this.report_watch_error(error, cx);
                        }
                        true
                    })
                    .is_ok_and(|current| current)
                {
                    return;
                }
                if poisoned {
                    break;
                }
            }
        }));
    }

    fn report_watch_error(&mut self, source: WatchError, cx: &mut Context<Self>) {
        let message = text::tree_watch_failed(error::details(&source));
        if self.watch_error.as_ref() != Some(&message) {
            error::log(text::tree_watch_unavailable(), &source);
            self.watch_error = Some(message);
            cx.notify();
        }
    }
}
