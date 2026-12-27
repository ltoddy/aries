use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{App, SharedString, WeakEntity};

use crate::i18n::tools as text;
use crate::workspace::files::file_actions::FileCommand;
use crate::workspace::files::file_tree::{DiskEntry, FileTree, TreeCommand};

impl FileTree {
    pub fn menu(
        &self,
        mut menu: PopupMenu,
        entry: DiskEntry,
        header: bool,
        owner: WeakEntity<Self>,
        cx: &App,
    ) -> PopupMenu {
        let busy = self.actions.read(cx).is_busy() || self.resolved_root.is_none();
        let is_root = entry.path == self.root;
        let parent = if entry.directory {
            entry.path.clone()
        } else {
            entry.path.parent().unwrap_or(&self.root).to_owned()
        };
        menu = menu.label(entry.label());
        menu = self.menu_item(
            menu,
            if entry.directory { text::expand_one_level() } else { text::open_file() },
            if entry.directory {
                TreeCommand::expand(&entry.path)
            } else {
                TreeCommand::open(entry.clone())
            },
            is_root,
            owner.clone(),
        );
        menu = menu.separator();
        for (label, command) in [
            (text::new_file_prompt(), FileCommand::create_file(self.root.clone(), parent.clone())),
            (text::new_folder_prompt(), FileCommand::create_directory(self.root.clone(), parent)),
        ] {
            menu = self.menu_item(menu, label, TreeCommand::file(command), busy, owner.clone());
        }
        menu = menu.separator();
        for (label, text) in [
            (text::copy_absolute_path(), entry.path.to_string_lossy().into_owned()),
            (
                text::copy_relative_path(),
                if is_root {
                    ".".into()
                } else {
                    entry
                        .path
                        .strip_prefix(&self.root)
                        .unwrap_or(&entry.path)
                        .to_string_lossy()
                        .into_owned()
                },
            ),
            (text::copy_name(), entry.label()),
        ] {
            menu = self.menu_item(menu, label, TreeCommand::copy(text), false, owner.clone());
        }
        menu = menu.separator();
        menu = self.menu_item(
            menu,
            text::rename_prompt(),
            TreeCommand::file(FileCommand::rename(self.root.clone(), entry.path.clone())),
            busy || is_root,
            owner.clone(),
        );
        menu = self.menu_item(
            menu,
            text::delete_prompt(),
            TreeCommand::file(FileCommand::delete(self.root.clone(), entry.path)),
            busy || is_root,
            owner.clone(),
        );
        if header {
            menu = menu.separator().label(text::project());
            for (label, command, disabled) in [
                (
                    text::new_root_file(),
                    TreeCommand::file(FileCommand::create_file(
                        self.root.clone(),
                        self.root.clone(),
                    )),
                    busy,
                ),
                (
                    text::new_root_folder(),
                    TreeCommand::file(FileCommand::create_directory(
                        self.root.clone(),
                        self.root.clone(),
                    )),
                    busy,
                ),
            ] {
                menu = self.menu_item(menu, label, command, disabled, owner.clone());
            }
        }
        menu
    }

    pub fn menu_item(
        &self,
        menu: PopupMenu,
        label: impl Into<SharedString>,
        command: TreeCommand,
        disabled: bool,
        owner: WeakEntity<Self>,
    ) -> PopupMenu {
        let root = self.root.clone();
        menu.item(PopupMenuItem::new(label).disabled(disabled).on_click(move |_, window, cx| {
            let owner = owner.clone();
            let root = root.clone();
            let command = command.clone();
            window.defer(cx, move |window, cx| {
                let _ = owner.update(cx, |this, cx| {
                    if this.root == root {
                        this.execute_command(command, window, cx);
                    }
                });
            });
        }))
    }
}
