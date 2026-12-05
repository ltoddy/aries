use gpui_kit::component::diff::DiffGutterMarker;

use crate::copy::copy_button;
use crate::workspace::diff::{diff_body, diff_toolbar};
use crate::workspace::files::EntryGitStatus;
use crate::workspace::git::diff_patch::ChangeBlock;
use crate::workspace::git::diff_view::*;

impl GitDiffView {
    pub fn render_file_selector(&self, path: &str, cx: &mut Context<Self>) -> AnyElement {
        let view = cx.weak_entity();
        let directory = self.directory.clone();
        let group = self.target.as_ref().map(|target| target.group);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                Button::new("select-diff-file")
                    .small()
                    .ghost()
                    .w_full()
                    .min_w_0()
                    .disabled(
                        self.controls_busy(cx)
                            || group.is_none_or(|group| self.group_targets(group).next().is_none()),
                    )
                    .accessibility_label(text::select_diff_file(path))
                    .tooltip(path.to_owned())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .w_full()
                            .min_w_0()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_left()
                                    .child(path.to_owned()),
                            )
                            .child(Icon::new(IconName::ChevronDown).size_3().flex_shrink_0()),
                    )
                    .dropdown_menu(move |mut menu, window, cx| {
                        menu = menu.scrollable(true);
                        let Some(entity) = view.upgrade() else {
                            return menu;
                        };
                        let current = entity.read(cx);
                        let Some(group) = group else {
                            return menu;
                        };
                        if current.directory != directory
                            || current.target.as_ref().is_none_or(|target| target.group != group)
                        {
                            return menu;
                        }
                        let busy = current.controls_busy(cx);
                        for target in current.group_targets(group) {
                            let selected = current.target.as_ref() == Some(target);
                            let target = target.clone();
                            let view = view.clone();
                            let directory = directory.clone();
                            menu = menu.item(
                                PopupMenuItem::new(target.path.to_string_lossy().into_owned())
                                    .checked(selected)
                                    .disabled(busy)
                                    .on_click(move |_, window, cx| {
                                        let _ = view.update(cx, |this, cx| {
                                            if this.directory == directory
                                                && this
                                                    .target
                                                    .as_ref()
                                                    .is_some_and(|current| current.group == group)
                                            {
                                                this.switch_file(target.clone(), window, cx);
                                            }
                                        });
                                    }),
                            );
                        }
                        menu.max_w(window.rem_size() * 32.)
                    }),
            )
            .into_any_element()
    }

    pub fn render_file_navigation(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(target) = self.target.as_ref() else {
            return div().into_any_element();
        };
        let ix = self.group_targets(target.group).position(|candidate| candidate == target);
        let count = self.group_targets(target.group).count();
        let position = ix.map(|ix| (ix + 1).to_string()).unwrap_or_else(|| "—".into());
        let busy = self.controls_busy(cx);
        div()
            .flex()
            .items_center()
            .gap_1()
            .flex_shrink_0()
            .child(
                div()
                    .id("diff-file-position")
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .aria_label(text::diff_position(target.group.title(), &position, count))
                    .child(format!("{position}/{count}")),
            )
            .child(
                Button::new("previous-diff-file")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::ChevronLeft)
                    .accessibility_label(text::previous_file())
                    .tooltip(text::previous_file())
                    .disabled(busy || self.adjacent_target(-1).is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.move_file(-1, window, cx))),
            )
            .child(
                Button::new("next-diff-file")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::ChevronRight)
                    .accessibility_label(text::next_file())
                    .tooltip(text::next_file())
                    .disabled(busy || self.adjacent_target(1).is_none())
                    .on_click(cx.listener(|this, _, window, cx| this.move_file(1, window, cx))),
            )
            .into_any_element()
    }

    pub fn render_file_summary(&self, cx: &mut Context<Self>) -> AnyElement {
        let state = self.state.read(cx);
        let Some(file) = state.files().first().filter(|_| !self.spinner && self.error.is_none())
        else {
            return div().into_any_element();
        };
        let status = match file.status() {
            DiffFileStatus::Added => Some(EntryGitStatus::added().label()),
            DiffFileStatus::Deleted => Some(EntryGitStatus::deleted().label()),
            DiffFileStatus::Renamed => Some(EntryGitStatus::renamed().label()),
            DiffFileStatus::Copied => Some(text::copied()),
            DiffFileStatus::Conflicted => Some(EntryGitStatus::conflicted().label()),
            _ => None,
        };
        div()
            .flex()
            .items_center()
            .gap_2()
            .flex_shrink_0()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .when(
                !matches!(file.status(), DiffFileStatus::Unchanged | DiffFileStatus::Conflicted),
                |summary| summary.child(format!("+{} −{}", file.additions(), file.deletions())),
            )
            .children(status)
            .into_any_element()
    }

    fn change_markers(&self, cx: &App) -> Vec<DiffGutterMarker> {
        let Some(target) = self.target.as_ref() else {
            return Vec::new();
        };
        let Some(model) = self.model.as_ref() else {
            return Vec::new();
        };
        let Some(file) = self.state.read(cx).files().first() else {
            return Vec::new();
        };
        let path = file.path().clone();
        let discardable = target.group == ChangeGroup::Unstaged && model.is_discardable();
        let apply_label = match target.group {
            ChangeGroup::Unstaged => text::stage_block(),
            ChangeGroup::Staged => text::unstage_block(),
        };
        let mut markers = Vec::new();
        for block in model.blocks() {
            let Some((side, line)) = marker_position(block) else {
                continue;
            };
            let position = DiffLinePosition::new(path.clone(), side, line as usize);
            markers.push(
                DiffGutterMarker::new(("diff-apply", block.index()), position)
                    .with_label(apply_label),
            );
            if discardable && let Some(line) = block.original() {
                let position =
                    DiffLinePosition::new(path.clone(), DiffSide::Original, line as usize);
                markers.push(
                    DiffGutterMarker::new(("diff-discard", block.index()), position)
                        .with_label(text::discard_block()),
                );
            }
        }
        markers
    }
}

impl Render for GitDiffView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(target) = self.target.as_ref() else {
            return div().into_any_element();
        };
        let path = target.path.to_string_lossy().into_owned();
        let title = self
            .state
            .read(cx)
            .files()
            .first()
            .and_then(|file| match (file.original_path(), file.modified_path()) {
                (Some(old), Some(new)) if old != new => Some(format!("{old} → {new}")),
                _ => None,
            })
            .unwrap_or_else(|| path.clone());
        let has_diff = self.error.is_none() && !self.state.read(cx).files().is_empty();
        let body = if let Some(error) = &self.error {
            div()
                .p_4()
                .text_sm()
                .text_color(cx.theme().danger)
                .whitespace_normal()
                .child(text::diff_read_failed(error))
                .into_any_element()
        } else if self.state.read(cx).files().is_empty() {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .child(if self.spinner { text::reading_diff() } else { text::empty_diff() })
                .into_any_element()
        } else {
            let view = cx.weak_entity();
            let menu_view = view.clone();
            let click_view = view.clone();
            let marker_snapshot = self.tool_snapshot();
            let markers = self.change_markers(cx);
            let marked = !markers.is_empty();
            let mut diff = diff_body(&self.state)
                .gutter_markers(markers)
                .decorations(self.decorations.clone())
                .on_line_click(move |position, _, _, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.set_location(position.clone(), cx);
                    });
                });
            if marked {
                diff = diff.render_gutter_marker(move |marker, _, cx| {
                    let Some(view) = click_view.upgrade() else {
                        return div().into_any_element();
                    };
                    let position = marker.position().clone();
                    let icon = match position.side() {
                        DiffSide::Original => IconName::ChevronsRight,
                        DiffSide::Modified => IconName::ChevronsLeft,
                    };
                    let (actions, busy) = {
                        let this = view.read(cx);
                        (this.marker_actions(&marker_snapshot, &position), this.writes_busy(cx))
                    };
                    let label = match actions.len() {
                        0 => text::this_block(),
                        1 => actions[0].2,
                        _ => text::block_actions(),
                    };
                    let view = click_view.clone();
                    let button = Button::new(marker.id().clone())
                        .xsmall()
                        .ghost()
                        .compact()
                        .icon(icon)
                        .accessibility_label(label)
                        .tooltip(label)
                        .disabled(busy || actions.is_empty());
                    let snapshot = marker_snapshot.clone();
                    let menu_view = view.clone();
                    let menu_snapshot = snapshot.clone();
                    let apply = move |action, window: &mut Window, cx: &mut App| {
                        let _ = view.update(cx, |this, cx| {
                            this.apply_marker_action(
                                &snapshot,
                                position.clone(),
                                action,
                                window,
                                cx,
                            );
                        });
                    };
                    match actions.as_slice() {
                        [] => button.into_any_element(),
                        [(_, action, _)] => {
                            let action = *action;
                            button
                                .on_click(move |_, window, cx| apply(action, window, cx))
                                .into_any_element()
                        },
                        _ => button
                            .dropdown_menu(move |mut menu, _, cx| {
                                if !menu_view
                                    .upgrade()
                                    .is_some_and(|view| menu_snapshot.is_current(view.read(cx)))
                                {
                                    return menu;
                                }
                                for &(_, action, label) in &actions {
                                    let apply = apply.clone();
                                    menu =
                                        menu.item(PopupMenuItem::new(label).on_click(
                                            move |_, window, cx| apply(action, window, cx),
                                        ));
                                }
                                menu
                            })
                            .into_any_element(),
                    }
                });
            }
            div()
                .id("git-diff-selection-menu")
                .size_full()
                .min_w_0()
                .min_h_0()
                .child(diff.size_full())
                .context_menu(move |menu, _, cx| {
                    if let Some(view) = menu_view.upgrade() {
                        view.update(cx, |this, cx| this.selection_menu(menu, cx))
                    } else {
                        menu
                    }
                })
                .into_any_element()
        };
        div()
            .id("git-diff-view")
            .key_context("GitDiff")
            .when(!has_diff, |view| view.track_focus(&self.state.focus_handle(cx)))
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .capture_action(cx.listener(
                |this, _: &gpui_kit::component::input::Search, window, cx| {
                    this.show_search(window, cx);
                    cx.stop_propagation();
                },
            ))
            .capture_action(cx.listener(
                |this, action: &gpui_kit::component::input::Enter, window, cx| {
                    if !action.secondary
                        && this.search_open
                        && this
                            .search_input
                            .as_ref()
                            .is_some_and(|input| input.focus_handle(cx).is_focused(window))
                    {
                        this.move_match(action.shift, cx);
                        cx.stop_propagation();
                    }
                },
            ))
            .capture_action(cx.listener(
                |this, _: &gpui_kit::component::input::Escape, window, cx| {
                    if this.search_open {
                        this.close_search(window, cx);
                    } else {
                        this.close(window, cx);
                    }
                    cx.stop_propagation();
                },
            ))
            .child(self.render_header(path, &title, cx))
            .child(self.render_toolbar(cx))
            .when(self.search_open, |view| view.child(self.render_search(window, cx)))
            .when_some(self.tool_error.clone(), |view, error| {
                view.child(div().px_3().py_1().text_sm().text_color(cx.theme().danger).child(error))
            })
            .child(div().flex_1().min_w_0().min_h_0().child(body))
            .into_any_element()
    }
}

impl GitDiffView {
    fn render_header(&self, path: String, title: &str, cx: &mut Context<Self>) -> Div {
        diff_toolbar(cx)
            .gap_2()
            .flex_wrap()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .flex_1()
                    .min_w(rems(12.))
                    .child(self.render_file_selector(title, cx))
                    .child(
                        div().flex().items_center().flex_shrink_0().child(
                            copy_button(
                                SharedString::from(format!("copy-diff-path:{path}")),
                                path,
                                text::copy_file_path(),
                            )
                            .small(),
                        ),
                    ),
            )
            .child(self.render_file_summary(cx))
            .child(self.render_file_navigation(cx))
            .child(
                Button::new("open-diff-source")
                    .small()
                    .ghost()
                    .label(text::view_full_file())
                    .on_click(cx.listener(|this, _, window, cx| this.open_source(window, cx))),
            )
            .when(self.spinner, |toolbar| toolbar.child(Spinner::new().small()))
            .child(
                Button::new("refresh-diff")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::RefreshCw)
                    .disabled(self.controls_busy(cx))
                    .accessibility_label(text::refresh_diff())
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
            .child(
                Button::new("close-diff")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::X)
                    .accessibility_label(text::close_diff())
                    .tooltip(text::close_diff_tip())
                    .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
            )
    }

    fn render_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let toolbar_snapshot = self.tool_snapshot();
        let mode = self.state.read(cx).mode();
        let added_file = self.is_added_file(cx);
        diff_toolbar(cx)
            .gap_1()
            .capture_any_mouse_down(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if event.button == MouseButton::Left {
                    this.restore_tool_snapshot(&toolbar_snapshot, cx);
                }
            }))
            .child(
                Button::new("unified-diff")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::Square)
                    .accessibility_label(text::unified_diff())
                    .tooltip(text::unified_diff())
                    .selected(mode == DiffMode::Unified)
                    .when(mode == DiffMode::Unified, |button| {
                        button
                            .bg(cx.theme().foreground.opacity(0.08))
                            .text_color(cx.theme().foreground)
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.set_mode(DiffMode::Unified, cx))),
            )
            .child(
                Button::new("split-diff")
                    .small()
                    .ghost()
                    .compact()
                    .icon(IconName::Columns2)
                    .accessibility_label(text::split_diff())
                    .tooltip(if added_file { text::unified_only() } else { text::split_diff() })
                    .disabled(added_file)
                    .selected(mode == DiffMode::Split)
                    .when(mode == DiffMode::Split, |button| {
                        button
                            .bg(cx.theme().foreground.opacity(0.08))
                            .text_color(cx.theme().foreground)
                    })
                    .on_click(cx.listener(|this, _, _, cx| this.set_mode(DiffMode::Split, cx))),
            )
            .flex_wrap()
            .child(self.render_write_action(cx))
            .child(self.render_discard_action(cx))
            .child(self.render_tools(cx))
    }
}

fn marker_position(block: &ChangeBlock) -> Option<(DiffSide, u32)> {
    match (block.modified(), block.original()) {
        (Some(line), _) => Some((DiffSide::Modified, line)),
        (None, Some(line)) => Some((DiffSide::Original, line)),
        (None, None) => None,
    }
}
