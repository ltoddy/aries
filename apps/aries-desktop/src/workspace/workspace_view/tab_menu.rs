use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::{App, Context, SharedString, WeakEntity, Window};

use crate::i18n::workspace as text;
use crate::workspace::workspace_view::{
    FileTabCommand, SplitSide, TabCommand, TabGroup, WorkspaceView,
};

fn tab_menu_item(
    label: impl Into<SharedString>,
    disabled: bool,
    owner: &WeakEntity<WorkspaceView>,
    execute: impl Fn(&mut WorkspaceView, &mut Window, &mut Context<WorkspaceView>) + Clone + 'static,
) -> PopupMenuItem {
    let owner = owner.clone();
    PopupMenuItem::new(label).disabled(disabled).on_click(move |_, window, cx| {
        let owner = owner.clone();
        let execute = execute.clone();
        window.defer(cx, move |window, cx| {
            let _ = owner.update(cx, |this, cx| execute(this, window, cx));
        });
    })
}

impl WorkspaceView {
    pub fn tab_menu(
        &self,
        mut menu: PopupMenu,
        id: usize,
        owner: WeakEntity<Self>,
        cx: &App,
    ) -> PopupMenu {
        let Some(tab) = self.tabs.iter().find(|tab| tab.id() == id) else {
            return menu;
        };
        if let Some(view) = tab.file() {
            let ready = view.read(cx).is_ready();
            let open = view.read(cx).is_open();
            let loading = view.read(cx).is_loading();
            let search = text::search_file(crate::keymap::FIND_FILE_LABEL);
            let copy = text::copy_contents(crate::keymap::COPY_CONTENTS_LABEL);
            for (label, command, disabled) in [
                (SharedString::from(search), FileTabCommand::search(), !ready),
                (copy.into(), FileTabCommand::copy_all(), !ready),
                (text::reload_file().into(), FileTabCommand::reload(), !open || loading),
                (text::copy_absolute_path().into(), FileTabCommand::copy_absolute_path(), !open),
                (text::copy_relative_path().into(), FileTabCommand::copy_relative_path(), !open),
                (text::locate_file().into(), FileTabCommand::locate(), !open),
            ] {
                menu =
                    menu.item(tab_menu_item(label, disabled, &owner, move |this, window, cx| {
                        this.execute_file_tab_command(id, command, window, cx);
                    }));
            }
            menu = menu.separator();
        }
        if let Some(group) = self.tab_groups.containing(id) {
            let target = group.id();
            for (label, side) in [
                (text::split_right(), SplitSide::right()),
                (text::split_down(), SplitSide::bottom()),
            ] {
                menu = menu.item(tab_menu_item(
                    label,
                    !self.can_split_tab(id, target, side, cx),
                    &owner,
                    move |this, window, cx| this.split_tab(id, target, side, window, cx),
                ));
            }
            menu = menu.separator();
        }
        let closable = self
            .tab_groups
            .containing(id)
            .into_iter()
            .flat_map(TabGroup::tabs)
            .filter_map(|id| self.tab_index(*id).map(|ix| &self.tabs[ix]))
            .filter(|tab| !tab.is_pending(cx));
        let has_others = closable.clone().any(|tab| tab.id() != id);
        let has_closable = has_others || !tab.is_pending(cx);
        let (close_others, close_all) = if self.tab_groups.is_split() {
            (text::close_other_group_tabs(), text::close_all_group_tabs())
        } else {
            (text::close_other_tabs(), text::close_all_tabs())
        };
        for (label, command, disabled) in [
            (text::close(), TabCommand::close(id), tab.is_pending(cx)),
            (close_others, TabCommand::close_others(id), !has_others),
            (close_all, TabCommand::close_all(id), !has_closable),
        ] {
            menu = menu.item(tab_menu_item(label, disabled, &owner, move |this, window, cx| {
                this.execute_tab_command(command, window, cx);
            }));
        }
        menu
    }
}
