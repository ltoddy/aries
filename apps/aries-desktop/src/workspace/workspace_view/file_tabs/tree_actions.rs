use std::path::{Path, PathBuf};

use gpui_kit::{App, Context, Window};

use crate::workspace::files::{FileActionEvent, FileTree, OpenFile};
use crate::workspace::workspace_view::{FileTab, WorkspaceTab, WorkspaceView};

enum FileTabAction {
    Retarget(OpenFile),
    Reload,
    Close,
}

impl FileTabAction {
    fn for_event(
        file: &FileTab,
        event: &FileActionEvent,
        tree: &FileTree,
        cx: &App,
    ) -> Option<Self> {
        let target = file.pending_target().or_else(|| file.view().read(cx).target())?;
        let primary = tree.normalize_path(target.path());
        let canonical = file.canonical_path().map(|path| tree.normalize_path(path));
        let canonical_matches =
            |root: &Path| canonical.as_ref().is_some_and(|path| path.starts_with(root));
        let matches = |root: &Path| primary.starts_with(root) || canonical_matches(root);
        match event {
            FileActionEvent::Renamed { from, to } => rebased_path(&primary, from, to)
                .map(|path| {
                    let directory = tree.normalize_path(target.directory());
                    let directory = rebased_path(&directory, from, to)
                        .unwrap_or_else(|| target.directory().to_owned());
                    let mut updated = OpenFile::new(directory, path);
                    if let Some(line) = target.line() {
                        updated = updated.with_line(line);
                    }
                    updated
                })
                .or_else(|| canonical_matches(from).then(|| target.clone()))
                .map(Self::retarget),
            FileActionEvent::Deleted(path) if matches(path) => Some(Self::close()),
            FileActionEvent::Refresh(path) if matches(path) => Some(Self::reload()),
            _ => None,
        }
    }

    fn retarget(target: OpenFile) -> Self {
        Self::Retarget(target)
    }

    fn close() -> Self {
        Self::Close
    }

    fn reload() -> Self {
        Self::Reload
    }
}

fn rebased_path(path: &Path, from: &Path, to: &Path) -> Option<PathBuf> {
    let relative = path.strip_prefix(from).ok()?;
    Some(if relative.as_os_str().is_empty() { to.to_owned() } else { to.join(relative) })
}

fn normalize_event(event: FileActionEvent, tree: &FileTree) -> FileActionEvent {
    match event {
        FileActionEvent::Renamed { from, to } => {
            FileActionEvent::renamed(tree.normalize_path(from), tree.normalize_path(to))
        },
        FileActionEvent::Deleted(path) => FileActionEvent::deleted(tree.normalize_path(path)),
        FileActionEvent::Refresh(path) => FileActionEvent::refresh(tree.normalize_path(path)),
        FileActionEvent::Created(path) => FileActionEvent::created(tree.normalize_path(path)),
    }
}

impl WorkspaceView {
    pub fn on_file_action(
        &mut self,
        event: FileActionEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tree = self.file_tree.read(cx);
        let event = normalize_event(event, tree);
        let actions: Vec<_> = self
            .tabs
            .iter()
            .filter_map(|tab| {
                let WorkspaceTab::File(file) = tab else { return None };
                Some((tab.id(), FileTabAction::for_event(file, &event, tree, cx)?))
            })
            .collect();
        for (id, action) in actions {
            match action {
                FileTabAction::Retarget(target) => self.retarget_file_tab(id, target, window, cx),
                FileTabAction::Reload => self.refresh_file_tab(id, window, cx),
                FileTabAction::Close => self.close_tab(id, cx),
            }
        }
        self.sync_file_directory(cx);
        cx.notify();
    }
}
