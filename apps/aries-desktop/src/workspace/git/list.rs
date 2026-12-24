use std::path::Path;
use std::time::Instant;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::tools as text;
use crate::workspace::SessionView;
use crate::workspace::files::{file_icon, git_status_marker};
use crate::workspace::git::index::IndexAction;
use crate::workspace::git::motion::GitRow;
use crate::workspace::git::panel::GitPanel;
use crate::workspace::git::repository::ChangeGroup;

pub struct GitChangeList<'a> {
    panel: &'a GitPanel,
    view: &'a Entity<SessionView>,
    group: ChangeGroup,
}

impl<'a> GitChangeList<'a> {
    pub fn new(panel: &'a GitPanel, view: &'a Entity<SessionView>, group: ChangeGroup) -> Self {
        Self { panel, view, group }
    }

    pub fn render(&self, cx: &App) -> AnyElement {
        let view = self.view;
        let group = self.group;
        let conversation = self.panel;
        let count = conversation.motion().rows(group).count();
        let live_count = conversation.motion().rows(group).filter(|row| !row.is_exiting()).count();
        let title = div()
            .flex_shrink_0()
            .text_xs()
            .text_color(cx.theme().muted_foreground)
            .child(format!("{} · {live_count}", group.title()));
        if count == 0 {
            return div().flex_shrink_0().flex().flex_col().gap_1().child(title).into_any_element();
        }
        let scroll = conversation.motion().scroll(group);
        let view = view.clone();
        div()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(title)
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(
                        uniform_list(group.id(), count, move |range, _, cx| {
                            let owner = view.read(cx);
                            let panel = owner.git_panel();
                            let now = cx.background_executor().now();
                            panel
                                .motion()
                                .rows(group)
                                .skip(range.start)
                                .take(range.len())
                                .map(|row| render_git_change_row(row, &view, panel, group, now, cx))
                                .collect()
                        })
                        .track_scroll(scroll)
                        .size_full(),
                    )
                    .vertical_scrollbar(scroll),
            )
            .into_any_element()
    }
}

fn render_file_label(path: impl AsRef<Path>, selected: bool, cx: &App) -> Div {
    let path = path.as_ref();
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned();
    let parent = path.parent().filter(|parent| !parent.as_os_str().is_empty());
    div()
        .flex()
        .items_baseline()
        .gap_1p5()
        .w_full()
        .min_w_0()
        .text_left()
        .child(
            div()
                .min_w_0()
                .when(parent.is_some(), |name| name.max_w(relative(0.75)))
                .truncate()
                .text_ellipsis_middle()
                .text_sm()
                .when(selected, |name| name.font_weight(FontWeight::SEMIBOLD))
                .child(name),
        )
        .when_some(parent, |label, parent| {
            label.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_ellipsis_start()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(parent.display().to_string()),
            )
        })
}

fn render_git_change_row(
    row: &GitRow,
    view: &Entity<SessionView>,
    conversation: &GitPanel,
    group: ChangeGroup,
    now: Instant,
    cx: &App,
) -> AnyElement {
    let directory = conversation.directory();
    let busy = conversation.is_index_busy();
    let file = row.file();
    let loading = conversation
        .pending_index()
        .is_some_and(|(path, action)| path == file.path() && *action == group.action());
    let path = SharedString::from(file.path().to_string_lossy().into_owned());
    let status = file.entry_status();
    let action = group.action();
    let action_label = match action {
        IndexAction::Stage => text::stage(),
        IndexAction::Unstage => text::unstage(),
    };
    let view = view.clone();
    let target = file.path().to_owned();
    let directory = directory.to_owned();
    let diff_view = view.clone();
    let diff_target = target.clone();
    let diff_directory = directory.clone();
    let selected = conversation.diff().read(cx).is_selected(file.path(), group);
    div()
        .id(path.clone())
        .h_7()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap_1()
        .px_1()
        .rounded(cx.theme().radius_tokens().sm)
        .border_1()
        .border_color(cx.theme().transparent)
        .when(selected, |row| {
            row.bg(cx.theme().list_active).border_color(cx.theme().list_active_border)
        })
        .opacity(row.visibility().sample(now))
        .hover(|style| {
            if !selected && !row.is_exiting() && !busy {
                style.bg(cx.theme().list_hover)
            } else {
                style
            }
        })
        .aria_label(format!("{path} · {}", status.label()))
        .child(if loading {
            div()
                .size_6()
                .flex_shrink_0()
                .flex()
                .items_center()
                .justify_center()
                .child(Spinner::new().small())
                .into_any_element()
        } else {
            Checkbox::new("index-action")
                .small()
                .size_6()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .checked(group == ChangeGroup::Staged)
                .accessibility_label(text::index_action(action_label, target.display()))
                .tooltip(action_label)
                .disabled(busy || row.is_exiting() || file.status().is_conflicted())
                .on_change(move |_, window, cx| {
                    view.update(cx, |this, cx| {
                        if this.directory() == directory {
                            this.with_git_panel(|panel| {
                                panel.change_git_index(&target, action, window, cx);
                            });
                        }
                    });
                })
                .into_any_element()
        })
        .child(
            Button::new("file-path")
                .ghost()
                .small()
                .flex_1()
                .min_w_0()
                .px_0()
                .selected(selected)
                .aria_selected(selected)
                .bg(cx.theme().transparent)
                .text_color(cx.theme().foreground)
                .disabled(row.is_exiting())
                .accessibility_label(text::view_diff(&path, group.title()))
                .tooltip(path)
                .icon(file_icon(file.path()))
                .child(render_file_label(file.path(), selected, cx))
                .on_click(move |_, window, cx| {
                    diff_view.update(cx, |this, cx| {
                        if this.directory() == diff_directory {
                            this.with_git_panel(|panel| {
                                panel.open_diff(&diff_target, group, window, cx);
                            });
                        }
                    });
                }),
        )
        .child(
            git_status_marker(Some(status), cx)
                .id("file-status")
                .opacity(row.status().sample(now))
                .tooltip(move |window, cx| Tooltip::new(status.label()).build(window, cx)),
        )
        .child(
            div().flex_shrink_0().opacity(row.lines().sample(now)).child(file.lines().render(cx)),
        )
        .into_any_element()
}
