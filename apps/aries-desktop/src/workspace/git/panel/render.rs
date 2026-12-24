use crate::workspace::git::panel::*;

impl GitPanel {
    pub fn render(
        &self,
        view: &Entity<SessionView>,
        window: &mut Window,
        cx: &mut Context<SessionView>,
    ) -> AnyElement {
        let now = cx.background_executor().now();
        if self.motion.summary().active(now)
            || self.motion.all_rows().iter().any(|row| {
                row.visibility().active(now) || row.status().active(now) || row.lines().active(now)
            })
        {
            window.request_animation_frame();
        }
        let summary = self
            .read_error
            .as_ref()
            .map(text::git_read_failed)
            .unwrap_or_else(|| self.info.as_ref().map(GitInfo::summary).unwrap_or_default());
        let summary_opacity = self.motion.summary().sample(now);
        let mut panel = div()
            .id("sidebar-git-changes")
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .gap_2()
            .px_2()
            .py_1()
            .child(
                div()
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_2()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text::git_changes()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(
                                Button::new("refresh-git-info")
                                    .ghost()
                                    .small()
                                    .icon(IconName::RefreshCw)
                                    .loading(self.loading)
                                    .disabled(self.index_busy)
                                    .accessibility_label(text::refresh_changes())
                                    .tooltip(text::refresh_changes())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.with_git_panel(|panel| panel.watch_info(cx));
                                    })),
                            )
                            .child(
                                Button::new("recover-git-discard")
                                    .ghost()
                                    .small()
                                    .icon(IconName::Undo)
                                    .disabled(self.index_busy)
                                    .accessibility_label(text::restore_changes())
                                    .tooltip(text::restore_prompt())
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.with_git_panel(|panel| {
                                            panel.open_discard_backups(window, cx)
                                        });
                                    })),
                            ),
                    ),
            )
            .child(
                div()
                    .flex_shrink_0()
                    .relative()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(div().whitespace_normal().opacity(summary_opacity).child(summary))
                    .when_some(self.motion.previous_summary(), |summary, previous| {
                        summary.child(
                            div()
                                .absolute()
                                .top_0()
                                .left_0()
                                .w_full()
                                .whitespace_normal()
                                .opacity(1. - summary_opacity)
                                .child(previous),
                        )
                    }),
            );
        if let Some(error) = &self.watch_error {
            panel = panel.child(
                div()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(cx.theme().warning)
                    .whitespace_normal()
                    .child(text::auto_refresh_failed(error)),
            );
        }
        if self.info.is_none() && self.read_error.is_none() {
            return panel
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .whitespace_normal()
                        .child(text::not_repo()),
                )
                .into_any_element();
        }
        if self.motion.all_rows().is_empty() {
            return panel
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .whitespace_normal()
                        .child(text::no_changes()),
                )
                .into_any_element();
        }
        panel
            .child(GitChangeList::new(self, view, ChangeGroup::Staged).render(cx))
            .child(GitChangeList::new(self, view, ChangeGroup::Unstaged).render(cx))
            .into_any_element()
    }

    pub fn open_discard_backups(&self, window: &mut Window, cx: &mut Context<SessionView>) {
        let directory = self.cwd.clone();
        let backups_dir = self.backups_dir.clone();
        cx.spawn_in(window, async move |view, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let (backups, errors) = DiscardBackup::entries(&backups_dir, &directory)?;
                    let error = (!errors.is_empty()).then(|| {
                        let messages: Vec<_> = errors
                            .iter()
                            .map(|error| {
                                log(text::read_backup_record_failed(), error);
                                details(error)
                            })
                            .collect();
                        GitOperationError::backup_entries(errors.len(), messages.join("\n"))
                    });
                    Ok::<_, GitOperationError>((backups, error, directory))
                })
                .await;
            let (backups, error, directory) = match result {
                Ok(result) => result,
                Err(error) => {
                    if view
                        .update_in(cx, |_, window, cx| {
                            report(text::read_backup_failed().into(), &error, window, cx)
                        })
                        .is_err()
                    {
                        log(text::read_backup_failed(), &error);
                    }
                    return;
                },
            };
            let _ = view.update_in(cx, |session, window, cx| {
                if session.git_panel().directory() != directory {
                    return;
                }
                if let Some(error) = &error {
                    report(text::some_backups_failed().into(), error, window, cx);
                }
                let error = error.as_ref().map(|error| details(error));
                let owner = cx.weak_entity();
                window.open_dialog(cx, move |dialog, _, _| {
                    let backups = backups.clone();
                    let error = error.clone();
                    let owner = owner.clone();
                    let directory = directory.clone();
                    dialog.title(text::restore_discarded()).content(move |content, _, cx| {
                        let mut list = div()
                            .id("discard-backup-list")
                            .flex()
                            .flex_col()
                            .gap_2()
                            .max_h(rems(24.))
                            .overflow_y_scroll();
                        if let Some(error) = &error {
                            list = list.child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().warning)
                                    .whitespace_normal()
                                    .child(error.clone()),
                            );
                        }
                        if backups.is_empty() {
                            list = list.child(if error.is_some() {
                                text::no_readable_backups()
                            } else {
                                text::no_backups()
                            });
                        }
                        for backup in backups.iter().rev() {
                            let backup = backup.clone();
                            let owner = owner.clone();
                            let directory = directory.clone();
                            let label = SharedString::from(format!(
                                "{} · {}",
                                backup.path().display(),
                                backup
                                    .directory()
                                    .file_name()
                                    .unwrap_or_default()
                                    .to_string_lossy()
                            ));
                            list = list.child(Button::new(label.clone()).label(label).on_click(
                                move |_, window, cx| {
                                    let backup = backup.clone();
                                    let owner = owner.clone();
                                    let directory = directory.clone();
                                    window.close_dialog(cx);
                                    window.defer(cx, move |window, cx| {
                                        let _ = owner.update(cx, |session, cx| {
                                            session.with_git_panel(|panel| {
                                                if panel.directory() == directory {
                                                    panel.restore_diff(backup, window, cx);
                                                }
                                            });
                                        });
                                    });
                                },
                            ));
                        }
                        content.child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(text::restore_instructions()),
                                )
                                .child(list),
                        )
                    })
                });
            });
        })
        .detach();
    }
}
