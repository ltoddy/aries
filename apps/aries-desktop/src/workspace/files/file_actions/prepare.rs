use std::fs::Metadata;

use crate::i18n::tools as text;
use crate::workspace::files::file_actions::fs::{
    self, canonical_directory, check_containment, check_identity, entry_metadata, reject_git,
    require_absolute, same_entry,
};
use crate::workspace::files::file_actions::{
    FileActionError, FileActionEvent, FileCommand, PreparedAction,
};

impl PreparedAction {
    pub fn new(command: FileCommand) -> Result<Self, FileActionError> {
        let (root, parent, path) = match &command {
            FileCommand::CreateFile { root, parent }
            | FileCommand::CreateDirectory { root, parent } => (root, parent.as_path(), None),
            FileCommand::Rename { root, path } | FileCommand::Delete { root, path } => {
                let parent =
                    path.parent().ok_or_else(|| FileActionError::refused(text::no_parent()))?;
                (root, parent, Some(path))
            },
        };
        require_absolute(root)?;
        reject_git(root)?;
        let root = canonical_directory(root)?;
        require_absolute(parent)?;
        reject_git(parent)?;
        let parent = canonical_directory(parent)?;
        check_containment(&root, &parent)?;
        reject_git(&root)?;
        if root.parent().is_none() {
            return Err(FileActionError::refused(text::cannot_modify_fs_root()));
        }
        let root_metadata = entry_metadata(&root)?;
        let (path, metadata) = if let Some(path) = path {
            require_absolute(path)?;
            reject_git(path)?;
            let name = path
                .file_name()
                .ok_or_else(|| FileActionError::refused(text::cannot_modify_root_or_dot()))?;
            if name == "." || name == ".." {
                return Err(FileActionError::refused(text::cannot_modify_dot()));
            }
            let path = parent.join(name);
            if path == root {
                return Err(FileActionError::refused(text::cannot_modify_root()));
            }
            let metadata = entry_metadata(&path)?;
            if metadata.is_dir() && same_entry(&metadata, &root_metadata) {
                return Err(FileActionError::refused(text::cannot_modify_root()));
            }
            (path, Some(metadata))
        } else {
            (parent.clone(), None)
        };
        reject_git(&parent)?;
        reject_git(&path)?;
        let parent_metadata = entry_metadata(&parent)?;
        let command = match command {
            FileCommand::CreateFile { .. } => {
                FileCommand::create_file(root.clone(), parent.clone())
            },
            FileCommand::CreateDirectory { .. } => {
                FileCommand::create_directory(root.clone(), parent.clone())
            },
            FileCommand::Rename { .. } => FileCommand::rename(root.clone(), path),
            FileCommand::Delete { .. } => FileCommand::delete(root.clone(), path),
        };
        Ok(Self { command, root, root_metadata, parent, parent_metadata, entry_metadata: metadata })
    }

    pub fn command(&self) -> &FileCommand {
        &self.command
    }

    pub fn entry_metadata(&self) -> Option<&Metadata> {
        self.entry_metadata.as_ref()
    }

    fn revalidate(&self) -> Result<(), FileActionError> {
        let root = canonical_directory(&self.root)?;
        let parent = canonical_directory(&self.parent)?;
        if root != self.root || parent != self.parent {
            return Err(FileActionError::refused(text::directory_moved()));
        }
        check_containment(&root, &parent)?;
        check_identity(&root, &self.root_metadata)?;
        check_identity(&parent, &self.parent_metadata)?;
        if let Some(metadata) = &self.entry_metadata {
            check_identity(self.command.path(), metadata)?;
        }
        Ok(())
    }

    pub fn execute(&self, name: Option<&str>) -> Result<FileActionEvent, FileActionError> {
        self.revalidate()?;
        fs::execute(self, name)
    }
}
