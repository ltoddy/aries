use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName;
use gpui_kit::base::GlobalState;
use gpui_kit::base::actions::{Confirm, SelectDown, SelectLeft, SelectRight, SelectUp};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, MoveDown, MoveUp, Search};
use gpui_kit::component::menu::DropdownMenu;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::tree::{Tree, TreeItem};
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::{Language, tools as text};
use crate::workspace::files::file_tree::rows::render_file_entry_row;
use crate::workspace::files::file_tree::{
    ConfirmEntry, DirectoryContents, DirectoryStatus, DiskEntry, FileTree, FindEntry,
    PreviousFocus, SEARCH_RESULT_LIMIT, TreeCommand, path_id,
};

impl FileTree {
    pub fn tree_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx) && !GlobalState::is_in_deferred_context(cx)
    }

    pub fn search_input_focused(&self, window: &Window, cx: &App) -> bool {
        self.search.input.focus_handle(cx).is_focused(window)
    }

    pub fn keyboard_available(&self, window: &mut Window, cx: &mut App) -> bool {
        (self.focus.contains_focused(window, cx) || self.search_input_focused(window, cx))
            && !window.has_active_dialog(cx)
            && !GlobalState::is_in_deferred_context(cx)
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.initialize_focus(window, cx);
        self.focus.focus(window, cx);
    }

    pub fn previous_focus(
        &mut self,
        _: &PreviousFocus,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.tree_focused(window, cx) || !self.keyboard_available(window, cx) {
            cx.propagate();
            return;
        }
        if !self.focus.is_focused(window) {
            self.focus.focus(window, cx);
        }
        window.focus_prev(cx);
    }

    pub fn initialize_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.focus_subscription.is_some() {
            return;
        }
        self.focus_out_subscription =
            Some(cx.on_focus_out(&self.focus, window, |_, _, _, cx| cx.notify()));
        self.focus_subscription = Some(cx.on_focus(&self.focus, window, |this, window, cx| {
            this.state.update(cx, |state, cx| {
                state.focus(window, cx);
                if state.selected_item().is_none() {
                    let mut ix = 0;
                    while let Some(entry) = state.entry(ix) {
                        if !entry.is_disabled() {
                            state.set_selected_index(Some(ix), cx);
                            break;
                        }
                        ix += 1;
                    }
                }
            });
            cx.notify();
        }));
    }
}

pub fn status_item(path: impl AsRef<Path>, label: String) -> TreeItem {
    let path = path.as_ref();
    TreeItem::new(format!("status:{}", path_id(path)), label).disabled(true)
}

pub fn build_items(
    path: impl AsRef<Path>,
    directories: &HashMap<PathBuf, DirectoryContents>,
    expanded: &HashSet<PathBuf>,
    paths: &mut HashMap<SharedString, DiskEntry>,
) -> Vec<TreeItem> {
    let path = path.as_ref();
    let Some(contents) = directories.get(path) else {
        return vec![status_item(path, text::expand_to_load().into())];
    };
    let mut items: Vec<TreeItem> = contents
        .entries
        .iter()
        .map(|entry| {
            let id = path_id(&entry.path);
            paths.insert(id.clone(), entry.clone());
            let item = TreeItem::new(id, entry.label()).folder(entry.directory);
            if entry.directory && expanded.contains(&entry.path) {
                item.children(build_items(&entry.path, directories, expanded, paths)).expanded(true)
            } else {
                item
            }
        })
        .collect();
    let status = match &contents.status {
        DirectoryStatus::Unloaded => items.is_empty().then(|| text::directory_waiting().into()),
        DirectoryStatus::Loading => items.is_empty().then(|| text::directory_loading().into()),
        DirectoryStatus::Loaded => items.is_empty().then(|| text::directory_empty().into()),
        DirectoryStatus::Failed(error) => Some(error.to_string()),
    };
    if let Some(status) = status {
        items.push(status_item(path, status));
    }
    items
}

impl Focusable for FileTree {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for FileTree {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let language = Language::current();
        if self.language != language {
            self.language = language;
            self.search.input.update(cx, |input, cx| {
                input.set_placeholder(text::file_search_placeholder(), window, cx)
            });
            self.remember_selection(cx);
            self.rebuild(cx);
        }
        self.initialize_focus(window, cx);
        let view = cx.weak_entity();
        let header_view = view.clone();
        let tree_state = self.state.clone();
        let generation = self.generation;
        let root = self.root.clone();
        let loading = !self.tasks.is_empty()
            || self.reveal_task.is_some()
            || self.git_task.is_some()
            || self.search.index_task.is_some()
            || self.search.filter_task.is_some()
            || self.actions.read(cx).is_busy();
        let focused = self.tree_focused(window, cx);
        let error = self
            .reveal_error
            .as_ref()
            .map(ToString::to_string)
            .or_else(|| self.actions.read(cx).error().map(str::to_owned))
            .or_else(|| self.git_error.clone())
            .or_else(|| self.watch_error.clone());
        div()
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .key_context("FileTree")
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(Self::find_entry))
            .capture_action(cx.listener(Self::escape_search))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_shrink_0()
                    .gap_1()
                    .px_3()
                    .py_1()
                    .child(
                        Icon::new(IconName::FolderTree)
                            .small()
                            .text_color(cx.theme().muted_foreground),
                    )
                    .child(
                        div()
                            .id("file-tree-directory")
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(
                                self.directory
                                    .file_name()
                                    .unwrap_or(self.directory.as_os_str())
                                    .to_string_lossy()
                                    .into_owned(),
                            )
                            .tooltip({
                                let directory = self.root.display().to_string();
                                move |window, cx| Tooltip::new(directory.clone()).build(window, cx)
                            }),
                    )
                    .when(loading, |header| header.child(Spinner::new().small()))
                    .child(
                        Button::new("search-project-files")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Search).size(rems(0.9375)))
                            .accessibility_label(text::search_project_files())
                            .tooltip_with_action(
                                text::search_project_files(),
                                &FindEntry::new(),
                                None,
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_command(TreeCommand::search(), window, cx)
                            })),
                    )
                    .child(
                        Button::new("locate-current-file")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::LocateFixed).size(rems(0.9375)))
                            .accessibility_label(text::locate_file())
                            .tooltip(text::locate_file())
                            .disabled(self.current_file.is_none())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_command(TreeCommand::locate(), window, cx)
                            })),
                    )
                    .child(
                        Button::new("collapse-file-tree")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::ListCollapse).size(rems(0.9375)))
                            .accessibility_label(text::collapse_all())
                            .tooltip(text::collapse_all())
                            .disabled(self.expanded.is_empty())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_command(TreeCommand::collapse(), window, cx)
                            })),
                    )
                    .child(
                        Button::new("refresh-file-tree")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::RefreshCw).size(rems(0.9375)))
                            .accessibility_label(text::refresh_tree())
                            .tooltip(text::refresh_tree())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.execute_command(TreeCommand::refresh(), window, cx)
                            })),
                    )
                    .child(
                        Button::new("file-tree-more")
                            .ghost()
                            .small()
                            .icon(Icon::new(IconName::Ellipsis).size(rems(0.9375)))
                            .accessibility_label(text::file_menu())
                            .tooltip(text::file_menu())
                            .dropdown_menu(move |menu, _, cx| {
                                let Some(view) = header_view.upgrade() else {
                                    return menu;
                                };
                                let this = view.read(cx);
                                if this.root != root || this.generation != generation {
                                    return menu;
                                }
                                let entry = this
                                    .selected_entry(cx)
                                    .unwrap_or_else(|| DiskEntry::new(&this.root, true, false));
                                this.menu(menu, entry, true, header_view.clone(), cx)
                            }),
                    ),
            )
            .when(self.search.active, |tree| {
                tree.child(
                    div()
                        .id("file-tree-search")
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .px_3()
                        .py_2()
                        .capture_action(cx.listener(|this, _: &Search, window, cx| {
                            if this.search_input_focused(window, cx)
                                && this.keyboard_available(window, cx)
                            {
                                this.start_search(None, window, cx);
                                cx.stop_propagation();
                            }
                        }))
                        .capture_action(cx.listener(|this, _: &MoveUp, window, cx| {
                            this.navigate_search(true, window, cx)
                        }))
                        .capture_action(cx.listener(|this, _: &MoveDown, window, cx| {
                            this.navigate_search(false, window, cx)
                        }))
                        .capture_action(cx.listener(|this, _: &SelectUp, window, cx| {
                            this.navigate_search(true, window, cx)
                        }))
                        .capture_action(cx.listener(|this, _: &SelectDown, window, cx| {
                            this.navigate_search(false, window, cx)
                        }))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(
                                    div().flex_1().min_w_0().child(
                                        Input::new(&self.search.input)
                                            .small()
                                            .aria_label(text::search_path()),
                                    ),
                                )
                                .child(
                                    Button::new("close-file-search")
                                        .ghost()
                                        .small()
                                        .icon(IconName::X)
                                        .accessibility_label(text::cancel_search())
                                        .tooltip(text::cancel_search_shortcut())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.leave_search(cx);
                                            this.focus(window, cx);
                                        })),
                                ),
                        )
                        .child(
                            div()
                                .id("file-tree-search-scope")
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(text::search_scope())
                                .tooltip(|window, cx| {
                                    Tooltip::new(text::search_scope_tip()).build(window, cx)
                                }),
                        )
                        .when(self.search.has_query(), |search| {
                            search.child(
                                div().text_xs().text_color(cx.theme().muted_foreground).child(
                                    if self.search.truncated {
                                        text::search_limit(SEARCH_RESULT_LIMIT)
                                    } else if self.search.index_task.is_some()
                                        || self.search.filter_task.is_some()
                                    {
                                        text::searching().into()
                                    } else {
                                        text::search_results(self.search.results.len())
                                    },
                                ),
                            )
                        }),
                )
            })
            .child(
                div()
                    .id("file-tree-content")
                    .flex_1()
                    .min_w_0()
                    .min_h_0()
                    .key_context("FileTreeContent")
                    .track_focus(&self.focus)
                    .border_1()
                    .border_color(if focused { cx.theme().ring } else { cx.theme().background })
                    .on_key_down(cx.listener(Self::typed_search))
                    .capture_action(cx.listener(|this, _: &SelectLeft, window, cx| {
                        if GlobalState::is_in_deferred_context(cx) && !this.tree_focused(window, cx)
                        {
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &SelectRight, window, cx| {
                        if GlobalState::is_in_deferred_context(cx) && !this.tree_focused(window, cx)
                        {
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &SelectUp, window, cx| {
                        if this.tree_focused(window, cx) && this.keyboard_available(window, cx) {
                            this.select_enabled(true, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &SelectDown, window, cx| {
                        if this.tree_focused(window, cx) && this.keyboard_available(window, cx) {
                            this.select_enabled(false, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(|this, _: &Confirm, window, cx| {
                        if this.tree_focused(window, cx) && this.keyboard_available(window, cx) {
                            this.confirm_entry(&ConfirmEntry::new(), window, cx);
                            cx.stop_propagation();
                        }
                    }))
                    .capture_action(cx.listener(Self::confirm_entry))
                    .on_action(cx.listener(Self::previous_focus))
                    .on_action(cx.listener(Self::rename_entry))
                    .on_action(cx.listener(Self::delete_entry))
                    .on_action(cx.listener(Self::copy_relative_path))
                    .child(Tree::new(&self.state, move |_, entry, _, _, cx| {
                        render_file_entry_row(entry, &view, &tree_state, generation, cx)
                    })),
            )
            .when_some(error, |tree, error| {
                tree.child(div().px_3().py_2().text_sm().text_color(cx.theme().danger).child(error))
            })
    }
}
