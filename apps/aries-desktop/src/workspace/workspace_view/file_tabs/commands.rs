use std::collections::VecDeque;
use std::path::Path;

use gpui_kit::{App, ClipboardItem, Context, Window};

use crate::workspace::files::OpenFile;
use crate::workspace::workspace_view::{Pane, PendingFileOperation, WorkspaceView};

#[derive(Clone, Copy)]
pub enum FileTabCommand {
    Search,
    CopyAll,
    Reload,
    CopyAbsolutePath,
    CopyRelativePath,
    Locate,
}

impl FileTabCommand {
    pub fn search() -> Self {
        Self::Search
    }

    pub fn copy_all() -> Self {
        Self::CopyAll
    }

    pub fn reload() -> Self {
        Self::Reload
    }

    pub fn copy_absolute_path() -> Self {
        Self::CopyAbsolutePath
    }

    pub fn copy_relative_path() -> Self {
        Self::CopyRelativePath
    }

    pub fn locate() -> Self {
        Self::Locate
    }
}

impl WorkspaceView {
    pub fn execute_file_tab_command(
        &mut self,
        id: usize,
        command: FileTabCommand,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(index) = self.tab_index(id) else {
            return;
        };
        let Some(view) = self.tabs[index].file().cloned() else {
            return;
        };
        let Some(target) = view.read(cx).target().cloned() else {
            return;
        };
        match command {
            FileTabCommand::Search => {
                if !view.read(cx).is_ready() {
                    return;
                }
                self.select_tab(index, window, cx);
                if self.active_id() != Some(id) {
                    return;
                }
                self.update_active_file_next_frame(id, window, cx, |view, window, cx| {
                    view.search(window, cx);
                });
            },
            FileTabCommand::CopyAll => view.update(cx, |view, cx| view.copy_all(cx)),
            FileTabCommand::Reload => {
                if !view.read(cx).is_loading() {
                    self.request_file_operations(
                        VecDeque::from([PendingFileOperation::reload(id)]),
                        window,
                        cx,
                    );
                }
            },
            FileTabCommand::CopyAbsolutePath => {
                cx.write_to_clipboard(ClipboardItem::new_string(
                    target.path().to_string_lossy().into_owned(),
                ));
            },
            FileTabCommand::CopyRelativePath => {
                let path = self.normalize_file_path(target.path(), cx);
                let directory = self.normalize_file_path(target.directory(), cx);
                let relative = path.strip_prefix(directory).unwrap_or(&path);
                cx.write_to_clipboard(ClipboardItem::new_string(
                    relative.to_string_lossy().into_owned(),
                ));
            },
            FileTabCommand::Locate => {
                self.select_tab(index, window, cx);
                if self.active_id() != Some(id) {
                    return;
                }
                self.file_tree.update(cx, |tree, cx| tree.reveal(target.path(), cx));
                self.select_sidebar_pane(Pane::files(), window, cx);
            },
        }
    }

    pub fn file_tab_title(&self, id: usize, target: &OpenFile, cx: &App) -> String {
        let name = target.path().file_name().unwrap_or(target.path().as_os_str());
        let mut duplicates = self
            .tabs
            .iter()
            .filter(|tab| tab.id() != id)
            .filter_map(|tab| tab.file()?.read(cx).target())
            .filter(|other| other.path().file_name() == Some(name))
            .peekable();
        if duplicates.peek().is_none() {
            return name.to_string_lossy().into_owned();
        }
        let parent = target.path().parent().unwrap_or(target.path());
        let directory = self.normalize_file_path(target.directory(), cx);
        let parent = self.normalize_file_path(parent, cx);
        let relative = parent.strip_prefix(&directory).unwrap_or(&parent);
        let same_parent = duplicates.any(|other| {
            let Some(parent) = other.path().parent() else { return false };
            let parent = self.normalize_file_path(parent, cx);
            let root = self.normalize_file_path(other.directory(), cx);
            parent.strip_prefix(root).unwrap_or(&parent) == relative
        });
        let parent = match (same_parent, relative.as_os_str().is_empty()) {
            (true, _) => parent.as_path(),
            (false, true) => Path::new("."),
            (false, false) => relative,
        };
        format!("{} — {}", name.to_string_lossy(), parent.display())
    }
}
