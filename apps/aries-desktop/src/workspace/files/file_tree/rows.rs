use gpui_kit::assets::IconName;
use gpui_kit::component::list::ListItem;
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::tree::{TreeEntry, TreeState};
use gpui_kit::component::{ActiveTheme, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::tools as text;
use crate::workspace::files::file_tree::{DiskEntry, FileTree};
use crate::workspace::files::git_status_marker;

pub fn render_file_entry_row(
    entry: &TreeEntry,
    view: &WeakEntity<FileTree>,
    tree_state: &Entity<TreeState>,
    generation: u64,
    cx: &App,
) -> ListItem {
    let id = entry.item().id.clone();
    let label = entry.item().label.clone();
    let tree = view.upgrade().map(|view| view.read(cx));
    let data = tree.and_then(|tree| tree.paths.get(&id));
    let status = tree.zip(data).and_then(|(tree, data)| tree.git_status.status(&data.path));
    let color = status.map_or(cx.theme().foreground, |status| status.color(cx));
    let tooltip = data.map_or_else(
        || label.to_string(),
        |data| {
            let status = status.map_or(text::no_git_status(), |status| status.label());
            format!("{} · {status}\n{}", data.kind(), data.path.display())
        },
    );
    let icon = if entry.is_disabled() {
        IconName::Info
    } else {
        let icon = data.map_or(IconName::File, DiskEntry::icon);
        if icon == IconName::Folder && entry.is_expanded() { IconName::FolderOpen } else { icon }
    };
    let chevron = if entry.is_expanded() { IconName::ChevronDown } else { IconName::ChevronRight };
    let menu_view = view.clone();
    let select_view = view.clone();
    let click_view = view.clone();
    let select_id = id.clone();
    let menu_id = id.clone();
    let click_state = tree_state.clone();
    ListItem::new(id.clone())
        .h_6()
        .py_0()
        .px_2()
        .text_sm()
        .accessibility_label(tooltip.clone())
        .tooltip(move |window, cx| Tooltip::new(tooltip.clone()).build(window, cx))
        .child(
            div()
                .id(SharedString::from(format!("file-tree-row:{id}")))
                .flex()
                .items_center()
                .gap_1()
                .w_full()
                .min_w_0()
                .pl(rems(entry.depth() as f32))
                .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                    let view = select_view.clone();
                    let id = select_id.clone();
                    window.defer(cx, move |_, cx| {
                        let _ = view.update(cx, |this, cx| {
                            if this.generation != generation || !this.paths.contains_key(&id) {
                                return;
                            }
                            this.cancel_reveal();
                            this.state.update(cx, |state, cx| {
                                if let Some(ix) = state.index_of(&id) {
                                    state.set_selected_index(Some(ix), cx);
                                }
                            });
                            this.remember_selection(cx);
                            cx.notify();
                        });
                    });
                })
                .child(div().w_4().flex_shrink_0().flex().items_center().justify_center().when(
                    entry.is_folder(),
                    |slot| {
                        slot.child(
                            Icon::new(chevron).xsmall().text_color(cx.theme().muted_foreground),
                        )
                    },
                ))
                .child(
                    div()
                        .size_4()
                        .flex_shrink_0()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(Icon::new(icon).small()),
                )
                .child(div().flex_1().min_w_0().truncate().text_color(color).child(label))
                .child(git_status_marker(status, cx))
                .context_menu(move |menu, _, cx| {
                    let Some(view) = menu_view.upgrade() else {
                        return menu;
                    };
                    let this = view.read(cx);
                    if this.generation != generation {
                        return menu;
                    }
                    let Some(entry) = this.paths.get(&menu_id).cloned() else {
                        return menu;
                    };
                    this.menu(menu, entry, false, menu_view.clone(), cx)
                }),
        )
        .on_click(move |_, window, cx| {
            let Ok(Some(reveal_id)) = click_view.update(cx, |this, cx| {
                if this.generation != generation {
                    return None;
                }
                this.cancel_reveal();
                this.reveal_error = None;
                cx.notify();
                Some(this.reveal_id)
            }) else {
                return;
            };
            click_state.update(cx, |state, cx| state.focus(window, cx));
            let view = click_view.clone();
            let id = id.clone();
            window.defer(cx, move |window, cx| {
                let _ = view.update(cx, |this, cx| {
                    this.clicked_entry(id.as_str(), generation, reveal_id, window, cx);
                });
            });
        })
}
