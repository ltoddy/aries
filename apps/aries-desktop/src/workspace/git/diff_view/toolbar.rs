use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonGroup, ButtonVariants};
use gpui_kit::component::diff::{DiffFileStatus, DiffMode};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Disableable, Selectable, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{AnyElement, App, Context, Div, MouseButton, MouseDownEvent, div};

use crate::i18n::tools as text;
use crate::workspace::diff::diff_toolbar;
use crate::workspace::files::EntryGitStatus;
use crate::workspace::git::diff_view::GitDiffView;
use crate::workspace::git::repository::LineChanges;

pub fn render_toolbar(view: &GitDiffView, cx: &mut Context<GitDiffView>) -> Div {
    let toolbar_snapshot = view.tool_snapshot();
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
        .child(view.render_block_navigation(cx))
        .child(div().flex_1())
        .when(view.spinner, |toolbar| toolbar.child(Spinner::new().small()))
        .child(view.render_file_summary(cx))
        .child(view.render_write_action(cx))
        .child(view.render_mode_switch(cx))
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
                        .on_click(cx.listener(|this, _, window, cx| this.show_search(window, cx))),
                )
                .child(view.render_file_menu(cx))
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
}
