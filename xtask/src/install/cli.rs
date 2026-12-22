use std::path::Path;
use std::process::Command;

use crate::cmd;

pub fn install(workspace_root: impl AsRef<Path>) {
    cmd::run(
        Command::new("cargo")
            .args(["install", "--path", "apps/aries-cli", "--force", "--locked"])
            .current_dir(workspace_root),
    );
}
