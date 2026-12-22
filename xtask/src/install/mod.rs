use std::path::Path;

pub mod cli;
pub mod desktop;

pub fn install_all(workspace_root: impl AsRef<Path>) {
    let workspace_root = workspace_root.as_ref();
    cli::install(workspace_root);
    desktop::install(workspace_root);
}
