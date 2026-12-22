use std::path::Path;
use std::process::Command;

use crate::cmd;

#[cfg(target_os = "macos")]
mod macos;

pub fn dev(workspace_root: impl AsRef<Path>) -> ! {
    let root = workspace_root.as_ref();
    cmd::run(
        Command::new("cargo")
            .args(["build", "--locked", "-p", "aries-cli", "-p", "aries-desktop"])
            .current_dir(root),
    );

    let target_directory = crate::target_directory(root, None);

    #[cfg(target_os = "macos")]
    macos::run(root, &target_directory);

    #[cfg(not(target_os = "macos"))]
    launch(&target_directory.join("debug").join(desktop_binary_name()))
}

pub fn launch(path: &Path) -> ! {
    let status = Command::new(path)
        .status()
        .unwrap_or_else(|error| panic!("failed to launch `{}`: {error}", path.display()));
    std::process::exit(status.code().unwrap_or(1));
}

#[cfg(not(target_os = "macos"))]
fn desktop_binary_name() -> std::path::PathBuf {
    std::path::PathBuf::from(format!("aries-desktop{}", std::env::consts::EXE_SUFFIX))
}
