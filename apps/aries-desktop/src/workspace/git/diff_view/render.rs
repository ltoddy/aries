use std::cell::Cell;
use std::rc::Rc;

use gpui_kit::component::button::ButtonGroup;
use gpui_kit::component::diff::{DiffChangeIndicator, DiffGutterMarker, DiffHoverHighlight};
use gpui_kit::component::menu::ShowContextMenu;

use crate::workspace::diff::{diff_body, diff_toolbar};
use crate::workspace::files::EntryGitStatus;
use crate::workspace::git::diff_operations::DiffAction;
use crate::workspace::git::diff_patch::ChangeBlock;
use crate::workspace::git::diff_view::tools::ToolSnapshot;
use crate::workspace::git::diff_view::*;
use crate::workspace::git::repository::LineChanges;

impl GitDiffView {
    fn render_file_summary(&self, cx: &App) -> AnyElement {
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
            .children(status)
            .when(file.is_binary(), |summary| summary.child(text::binary()))
            .when(file.additions() + file.deletions() > 0, |summary| {
                summary.child(LineChanges::text(file.additions(), file.deletions()).render(cx))
            })
            .into_any_element()
    }

    fn change_markers(&self, cx: &App) -> Vec<DiffGutterMarker> {
        let Some(target) = self.target.as_ref() else {
            return Vec::new();
        };
        let Some(model) = self.model.as_ref().filter(|model| model.partial_error().is_none())
        else {
            return Vec::new();
        };
        let Some(file) = self.state.read(cx).files().first() else {
            return Vec::new();
        };
        let path = file.path().clone();
        let discardable = self.split().is_none()
            && target.group == ChangeGroup::Unstaged
            && model.is_discardable();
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
            if discardable
                && side == DiffSide::Modified
                && let Some(line) = block.original()
            {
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

    fn render_unified(&self, marker_snapshot: ToolSnapshot, cx: &Context<Self>) -> AnyElement {
        let view = cx.weak_entity();
        let click_view = view.clone();
        let markers = self.change_markers(cx);
        let marked = !markers.is_empty();
        let mut diff = diff_body(&self.state)
            .border_0()
            .hover_highlight(DiffHoverHighlight::LineNumber)
            .change_indicator(DiffChangeIndicator::Signs)
            .gutter_markers(markers)
            .decorations(self.line_decorations(cx))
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
                let icon = match actions.as_slice() {
                    [(_, DiffAction::Stage, _)] => IconName::ChevronsLeft,
                    [(_, DiffAction::Unstage, _)] => IconName::ChevronsRight,
                    _ if position.side() == DiffSide::Original => IconName::ChevronsRight,
                    _ => IconName::ChevronsLeft,
                };
                let button = block_arrow(marker.id().clone(), icon, label)
                    .disabled(busy || actions.is_empty());
                let snapshot = marker_snapshot.clone();
                let menu_view = view.clone();
                let menu_snapshot = snapshot.clone();
                let apply = move |action, window: &mut Window, cx: &mut App| {
                    let _ = view.update(cx, |this, cx| {
                        this.apply_marker_action(&snapshot, position.clone(), action, window, cx);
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
                                menu = menu.item(
                                    PopupMenuItem::new(label)
                                        .on_click(move |_, window, cx| apply(action, window, cx)),
                                );
                            }
                            menu
                        })
                        .into_any_element(),
                }
            });
        }
        diff.size_full().into_any_element()
    }

    fn render_document(&self, target: &DiffTarget, cx: &mut Context<Self>) -> AnyElement {
        let surface = div().size_full().min_w_0().min_h_0();
        let view = cx.weak_entity();
        let snapshot = self.tool_snapshot();
        let split_id = self.split().map(Entity::entity_id);
        let pending = Rc::new(Cell::new(None));
        let surface = if let Some(split) = self.split() {
            let split = split.clone();
            let apply_view = view.clone();
            let apply_snapshot = snapshot.clone();
            let available = match target.group {
                ChangeGroup::Unstaged => DiffAction::stage(),
                ChangeGroup::Staged => DiffAction::unstage(),
            };
            let busy = self.writes_busy(cx);
            let controls = split.read(cx).gutter_controls(self.change_markers(cx), move |marker| {
                let arrow = |id: &'static str, icon, label, action| {
                    let enabled = !busy && action == available;
                    let view = apply_view.clone();
                    let snapshot = apply_snapshot.clone();
                    let position = marker.position().clone();
                    block_arrow(id, icon, label)
                        .w(relative(0.5))
                        .h_full()
                        .tab_stop(enabled)
                        .disabled(!enabled)
                        .on_click(move |_, window, cx| {
                            let _ = view.update(cx, |this, cx| {
                                this.apply_marker_action(
                                    &snapshot,
                                    position.clone(),
                                    action,
                                    window,
                                    cx,
                                );
                            });
                        })
                };
                div()
                    .id(marker.id().clone())
                    .flex()
                    .size_full()
                    .child(arrow(
                        "stage-block",
                        IconName::ChevronsLeft,
                        text::stage_block(),
                        DiffAction::stage(),
                    ))
                    .child(arrow(
                        "unstage-block",
                        IconName::ChevronsRight,
                        text::unstage_block(),
                        DiffAction::unstage(),
                    ))
                    .into_any_element()
            });
            let right = pending.clone();
            let left = pending.clone();
            surface
                .id(("git-diff-selection-menu", split.entity_id()))
                .relative()
                .overflow_hidden()
                .child(split.clone())
                .child(controls)
                .capture_any_mouse_down(move |event, _, cx| {
                    if event.button == MouseButton::Right {
                        right.set(Some((
                            event.button,
                            split.read(cx).selection_at(event.position, cx),
                        )));
                    }
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                        let Some(split) =
                            this.split().filter(|split| Some(split.entity_id()) == split_id)
                        else {
                            return;
                        };
                        let split = split.read(cx);
                        if event.click_count != 1
                            || split.icon_position_at(event.position, cx).is_none()
                            || this.writes_busy(cx)
                            || this
                                .model
                                .as_ref()
                                .is_none_or(|model| model.partial_error().is_some())
                        {
                            return;
                        }
                        let Some(selection) = split.selection_at(event.position, cx) else {
                            return;
                        };
                        left.set(Some((event.button, Some(selection))));
                        if !split.is_focused(window, cx) {
                            this.focus(window, cx);
                        }
                        window.dispatch_action(Box::new(ShowContextMenu), cx);
                        cx.stop_propagation();
                    }),
                )
        } else {
            surface
                .id("git-diff-selection-menu")
                .relative()
                .child(self.render_unified(snapshot.clone(), cx))
                .children(self.overview.clone().map(UnifiedOverview::ruler))
        };
        surface
            .context_menu(move |menu, _, cx| {
                let Some(view) = view.upgrade() else { return menu };
                view.update(cx, |this, cx| {
                    if !snapshot.is_current(this)
                        || this.error.is_some()
                        || this.split().map(Entity::entity_id) != split_id
                    {
                        return menu;
                    }
                    if let Some((button, selection)) = pending.take() {
                        this.set_split_selection(selection.as_ref(), cx);
                        if button == MouseButton::Left
                            && (this.writes_busy(cx) || this.selected_scope.is_none())
                        {
                            return menu;
                        }
                    }
                    this.selection_menu(menu, cx)
                })
            })
            .occlude(true)
            .into_any_element()
    }
}

impl Render for GitDiffView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(target) = self.target.as_ref() else {
            return div().into_any_element();
        };
        let has_diff = self.error.is_none()
            && (self.split().is_some() || !self.state.read(cx).files().is_empty());
        let body = if let Some(error) = &self.error {
            div()
                .p_4()
                .text_sm()
                .text_color(cx.theme().danger)
                .whitespace_normal()
                .child(text::diff_read_failed(error))
                .into_any_element()
        } else if has_diff {
            self.render_document(target, cx)
        } else {
            let message = if self.spinner {
                Some(text::reading_diff())
            } else {
                (!self.loading).then(text::empty_diff)
            };
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(cx.theme().muted_foreground)
                .children(message)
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
            .child(self.render_toolbar(cx))
            .when(self.search_open, |view| view.child(self.render_search(window, cx)))
            .when_some(self.tool_error.clone(), |view, error| {
                view.child(div().px_3().py_1().text_sm().text_color(cx.theme().danger).child(error))
            })
            .child(self.render_versions(target, cx))
            .child(div().flex_1().min_w_0().min_h_0().child(body))
            .when(has_diff && self.location.is_some(), |view| {
                view.child(self.render_selection_status(cx))
            })
            .into_any_element()
    }
}

impl GitDiffView {
    fn render_toolbar(&self, cx: &mut Context<Self>) -> Div {
        let toolbar_snapshot = self.tool_snapshot();
        diff_toolbar(cx)
            .min_w_0()
            .gap_2()
            .flex_wrap()
            .bg(cx.theme().muted.opacity(0.4))
            .capture_any_mouse_down(cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                if event.button == MouseButton::Left {
                    this.restore_tool_snapshot(&toolbar_snapshot, cx);
                }
            }))
            .child(self.render_block_navigation(cx))
            .child(div().flex_1())
            .when(self.spinner, |toolbar| toolbar.child(Spinner::new().small()))
            .child(self.render_file_summary(cx))
            .child(self.render_write_action(cx))
            .child(self.render_mode_switch(cx))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .child(
                        Button::new("search-diff")
                            .small()
                            .compact()
                            .ghost()
                            .icon(IconName::Search)
                            .accessibility_label(text::search_diff())
                            .tooltip(text::search_diff_tip())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.show_search(window, cx)),
                            ),
                    )
                    .child(self.render_file_menu(cx))
                    .child(
                        Button::new("close-diff")
                            .small()
                            .compact()
                            .ghost()
                            .icon(IconName::X)
                            .accessibility_label(text::close_diff())
                            .tooltip(text::close_diff_tip())
                            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                    ),
            )
    }

    fn render_mode_switch(&self, cx: &mut Context<Self>) -> ButtonGroup {
        let split = self.split().is_some();
        let single = self.continuous.is_none();
        ButtonGroup::new("diff-mode")
            .small()
            .compact()
            .outline()
            .disabled(self.error.is_some() || (single && self.state.read(cx).files().is_empty()))
            .child(
                Button::new("split-diff")
                    .icon(IconName::Columns2)
                    .accessibility_label(text::split_diff())
                    .tooltip(if single { text::unified_only() } else { text::split_diff() })
                    .disabled(single)
                    .selected(split)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.set_mode(DiffMode::Split, window, cx)
                    })),
            )
            .child(
                Button::new("unified-diff")
                    .icon(IconName::Square)
                    .accessibility_label(text::unified_diff())
                    .tooltip(text::unified_diff())
                    .selected(!split)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.set_mode(DiffMode::Unified, window, cx)
                    })),
            )
    }

    fn render_selection_status(&self, cx: &App) -> Div {
        let location = self.location.as_ref().map_or_else(String::new, |position| {
            if position.side() == DiffSide::Original {
                text::original_line(position.line())
            } else {
                text::modified_line(position.line())
            }
        });
        div()
            .flex_shrink_0()
            .min_w_0()
            .px_3()
            .py_1()
            .border_t_1()
            .border_color(cx.theme().border)
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(text::selection_status(self.selected_count, location))
    }
}

fn block_arrow(id: impl Into<ElementId>, icon: IconName, label: &'static str) -> Button {
    Button::new(id).xsmall().ghost().compact().icon(icon).accessibility_label(label).tooltip(label)
}

fn marker_position(block: &ChangeBlock) -> Option<(DiffSide, u32)> {
    match (block.modified(), block.original()) {
        (Some(line), _) => Some((DiffSide::Modified, line)),
        (None, Some(line)) => Some((DiffSide::Original, line)),
        (None, None) => None,
    }
}
