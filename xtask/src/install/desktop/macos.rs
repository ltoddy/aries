use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bundle::desktop::{APP_NAME, assemble_app_bundle};
use crate::cmd;
use crate::temp::TempDir;

const INSTALL_DIRECTORY: &str = "Applications";
const STAGE_PREFIX: &str = ".aries-install.";
const PREVIOUS_APP: &str = "previous.app";

pub fn install(workspace_root: impl AsRef<Path>) {
    let workspace_root = workspace_root.as_ref();
    let app_bundle = assemble_app_bundle(workspace_root, None);
    install_to_applications(&app_bundle);
}

fn install_to_applications(app_bundle: impl AsRef<Path>) {
    let app_bundle = app_bundle.as_ref();
    let home = std::env::var("HOME").expect("HOME environment variable is not set");
    let install_directory = PathBuf::from(home).join(INSTALL_DIRECTORY);
    let install_app = install_directory.join(APP_NAME);

    match fs::symlink_metadata(&install_app) {
        Ok(metadata) => {
            if metadata.file_type().is_symlink() || !metadata.is_dir() {
                panic!(
                    "refusing to replace non-directory or symbolic link: {}",
                    install_app.display()
                );
            }
        },
        Err(source) if source.kind() == ErrorKind::NotFound => {},
        Err(source) => panic!("failed to inspect `{}`: {source}", install_app.display()),
    }

    fs::create_dir_all(&install_directory).expect("failed to create ~/Applications directory");

    let stage = TempDir::create(&install_directory, STAGE_PREFIX);
    let staged_app = stage.path().join(APP_NAME);
    let previous_app = stage.path().join(PREVIOUS_APP);

    cmd::run(Command::new("ditto").arg(app_bundle).arg(&staged_app));
    cmd::run(Command::new("codesign").args(["--verify", "--deep", "--strict"]).arg(&staged_app));

    if install_app.is_dir() {
        fs::rename(&install_app, &previous_app)
            .expect("failed to move existing app into staging directory");
    }

    match fs::rename(&staged_app, &install_app) {
        Ok(()) => println!("Installed: {}", install_app.display()),
        Err(rename_error) => {
            if !previous_app.exists() {
                panic!("failed to install app: {rename_error}");
            }

            match fs::rename(&previous_app, &install_app) {
                Ok(()) => panic!("failed to install new app: {rename_error}"),
                Err(rollback_error) => {
                    let kept = stage.keep();
                    let saved_path = kept.join(PREVIOUS_APP);
                    eprintln!("Previous installation saved at: {}", saved_path.display());
                    panic!(
                        "failed to install new app: {rename_error}; failed to restore previous app: {rollback_error}"
                    );
                },
            }
        },
    }
}
