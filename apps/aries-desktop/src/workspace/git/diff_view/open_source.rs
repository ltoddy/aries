use std::num::NonZeroUsize;
use std::path::PathBuf;

use gpui_kit::component::diff::DiffSide;
use gpui_kit::{AppContext, Context, Window};

use crate::error::details;
use crate::i18n::tools as text;
use crate::workspace::files::OpenFile;
use crate::workspace::git::diff_view::GitDiffView;
use crate::workspace::git::error::RepositoryError;
use crate::workspace::git::repository::ChangeGroup;

impl GitDiffView {
    pub fn open_source(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(target) = self.target.as_ref() else {
            return;
        };
        let path = self
            .state
            .read(cx)
            .files()
            .first()
            .and_then(|file| file.modified_path())
            .map(|path| PathBuf::from(path.as_str()))
            .unwrap_or_else(|| target.path.clone());
        let line = self
            .location
            .as_ref()
            .filter(|position| {
                target.group == ChangeGroup::Unstaged && position.side() == DiffSide::Modified
            })
            .and_then(|position| NonZeroUsize::new(position.line()));
        let Some(host) = self.owner.upgrade().and_then(|owner| owner.read(cx).tab_host()) else {
            return;
        };
        let Some(navigation_revision) =
            host.upgrade().map(|host| host.read(cx).file_navigation_revision())
        else {
            return;
        };
        let directory = self.directory.clone();
        let revision = self.revision;
        let task = cx.background_spawn(async move {
            let repository = git2::Repository::discover(&directory).map_err(|source| {
                RepositoryError::git(text::discover_repo(), &directory, source)
            })?;
            Ok::<_, RepositoryError>(repository.workdir().unwrap_or(&directory).to_owned())
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = cx.update(|window, cx| {
                this.update(cx, |this, cx| {
                    if this.revision != revision || !this.is_open() {
                        return;
                    }
                    match result {
                        Ok(directory) => {
                            let target = OpenFile::new(directory, path);
                            let target = match line {
                                Some(line) => target.with_line(line),
                                None => target,
                            };
                            let owner = this.owner.clone();
                            window.defer(cx, move |window, cx| {
                                let _ = host.update(cx, |host, cx| {
                                    if host.file_navigation_revision() == navigation_revision
                                        && host.is_active_session(&owner)
                                    {
                                        host.open_file(target, window, cx);
                                    }
                                });
                            });
                        },
                        Err(error) => {
                            this.tool_error = Some(details(&error));
                            cx.notify();
                        },
                    }
                })
            });
        })
        .detach();
    }
}
