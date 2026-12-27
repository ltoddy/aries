use std::path::Path;

use gpui_kit::assets::IconName;
use gpui_kit::component::diff::DiffFile;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{App, Div, FontWeight, SharedString, div, relative};

use crate::copy::copy_button;
use crate::i18n::tools as text;
use crate::workspace::files::file_icon;
use crate::workspace::git::diff_view::{DiffTarget, GitDiffView};
use crate::workspace::git::repository::ChangeGroup;

impl GitDiffView {
    pub fn render_versions(&self, target: &DiffTarget, cx: &App) -> Div {
        let state = self.state.read(cx);
        let file = state.files().first().filter(|_| self.error.is_none());
        let path = SharedString::from(target.path.to_string_lossy().into_owned());
        let (original, modified) = match target.group {
            ChangeGroup::Staged => ("HEAD", text::staging_area()),
            ChangeGroup::Unstaged => (text::staging_area(), text::working_tree()),
        };
        let old_path = file.map_or(Some(&path), DiffFile::original_path);
        let new_path = file.map_or(Some(&path), DiffFile::modified_path);
        let modified_icon = new_path.map(|path| file_icon(Path::new(path.as_str())));
        let copy = copy_button(
            SharedString::from(format!("copy-diff-path:{path}")),
            path.clone(),
            text::copy_file_path(),
        )
        .small();
        let row = div()
            .flex()
            .items_stretch()
            .flex_shrink_0()
            .min_w_0()
            .h_7()
            .text_xs()
            .border_b_1()
            .border_color(cx.theme().border);
        if self.split().is_some() && self.error.is_none() {
            return row
                .child(
                    version_cell()
                        .w(relative(0.5))
                        .border_r_1()
                        .border_color(cx.theme().border)
                        .child(version_label(original, Some(IconName::LockKeyhole), cx))
                        .child(version_path("original-diff-path", old_path.cloned(), cx)),
                )
                .child(
                    version_cell()
                        .w(relative(0.5))
                        .child(version_label(modified, modified_icon, cx))
                        .child(version_path("modified-diff-path", new_path.cloned(), cx))
                        .child(copy),
                );
        }
        let label = version_cell()
            .w_full()
            .when(old_path.is_some(), |cell| {
                cell.child(version_label(original, Some(IconName::LockKeyhole), cx))
            })
            .when(old_path.is_some() && new_path.is_some(), |cell| {
                cell.child(
                    Icon::new(IconName::ArrowRight)
                        .size_3()
                        .text_color(cx.theme().muted_foreground),
                )
            })
            .when(new_path.is_some(), |cell| {
                cell.child(version_label(modified, modified_icon, cx))
            });
        let title = match (old_path, new_path) {
            (Some(old), Some(new)) if old != new => format!("{old} → {new}").into(),
            _ => path,
        };
        row.child(label.child(version_path("unified-diff-path", Some(title), cx)).child(copy))
    }
}

fn version_cell() -> Div {
    div().flex().items_center().min_w_0().gap_2().px_2()
}

fn version_label(label: &'static str, icon: Option<IconName>, cx: &App) -> Div {
    div()
        .flex()
        .items_center()
        .gap_1()
        .flex_shrink_0()
        .when_some(icon, |label, icon| {
            label.child(Icon::new(icon).size_3().text_color(cx.theme().muted_foreground))
        })
        .child(div().font_weight(FontWeight::MEDIUM).child(label))
}

fn version_path(id: &'static str, path: Option<SharedString>, cx: &App) -> impl IntoElement {
    let label = path.unwrap_or_else(|| text::absent_file().into());
    div()
        .id(id)
        .min_w_0()
        .flex_1()
        .truncate()
        .text_ellipsis_start()
        .font_family(cx.theme().mono_font_family.clone())
        .text_color(cx.theme().muted_foreground)
        .child(label.clone())
        .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
}
