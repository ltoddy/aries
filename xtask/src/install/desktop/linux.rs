use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bundle::desktop::{build_release, desktop_entry};

const BIN_DIRECTORY: &str = ".local/bin";
const APPLICATIONS_DIRECTORY: &str = ".local/share/applications";
const DESKTOP_FILE: &str = "aries-desktop.desktop";

pub fn install(workspace_root: impl AsRef<Path>) {
    let root = workspace_root.as_ref();
    let release_directory = build_release(root, None);

    let home = std::env::var("HOME").expect("HOME environment variable is not set");
    let bin_directory = PathBuf::from(&home).join(BIN_DIRECTORY);
    std::fs::create_dir_all(&bin_directory).expect("failed to create ~/.local/bin directory");

    install_binary(&release_directory.join("aries"), &bin_directory.join("aries"));
    let desktop_binary = bin_directory.join("aries-desktop");
    install_binary(&release_directory.join("aries-desktop"), &desktop_binary);

    let applications_directory = match std::env::var_os("XDG_DATA_HOME") {
        Some(data_home) => PathBuf::from(data_home).join("applications"),
        None => PathBuf::from(&home).join(APPLICATIONS_DIRECTORY),
    };
    std::fs::create_dir_all(&applications_directory)
        .expect("failed to create applications directory");

    let desktop_file = applications_directory.join(DESKTOP_FILE);
    let exec = desktop_binary.to_str().expect("install path must be valid UTF-8");
    let working_directory = bin_directory.to_str().expect("install path must be valid UTF-8");
    std::fs::write(&desktop_file, desktop_entry(exec, Some(working_directory)))
        .expect("failed to write .desktop entry");

    println!("Installed: {}", desktop_binary.display());
    println!("Desktop entry: {}", desktop_file.display());

    if !path_is_on_path(&bin_directory) {
        eprintln!(
            "Hint: add {} to PATH, e.g. export PATH=\"{}:$PATH\"",
            bin_directory.display(),
            bin_directory.display()
        );
    }

    let _ = Command::new("update-desktop-database").arg(&applications_directory).status();
}

fn install_binary(source: &Path, destination: &Path) {
    std::fs::copy(source, destination)
        .unwrap_or_else(|error| panic!("failed to copy `{}`: {error}", source.display()));
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(destination, std::fs::Permissions::from_mode(0o755)).unwrap_or_else(
        |error| panic!("failed to set permissions on `{}`: {error}", destination.display()),
    );
}

fn path_is_on_path(directory: &Path) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    std::env::split_paths(&path).any(|entry| entry == directory)
}
