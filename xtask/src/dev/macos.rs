use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use crate::cmd;
use crate::dev::launch;

const APP_NAME: &str = "Aries Desktop Dev.app";
const BUNDLE_IDENTIFIER: &str = "com.ltoddy.aries-desktop.dev";

pub fn run(root: &Path, target_directory: &Path) -> ! {
    let app = target_directory.join("dev").join(APP_NAME);
    let contents = app.join("Contents");
    let macos_directory = contents.join("MacOS");
    let info_plist = contents.join("Info.plist");

    let _ = fs::remove_dir_all(&app);
    fs::create_dir_all(&macos_directory).expect("failed to create dev app directory");

    let debug_directory = target_directory.join("debug");
    install_binary(&debug_directory.join("aries-desktop"), &macos_directory.join("aries-desktop"));
    install_binary(&debug_directory.join("aries"), &macos_directory.join("aries"));
    fs::copy(root.join("apps/aries-desktop/Info.plist"), &info_plist)
        .expect("failed to copy Info.plist");

    plutil_replace(&info_plist, "CFBundleIdentifier", BUNDLE_IDENTIFIER);
    cmd::run(
        Command::new("plutil")
            .args(["-insert", "CFBundlePackageType", "-string", "APPL"])
            .arg(&info_plist),
    );

    cmd::run(
        Command::new("codesign")
            .args(["--force", "--sign", "-"])
            .arg(macos_directory.join("aries")),
    );
    cmd::run(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app));

    launch(&macos_directory.join("aries-desktop"))
}

fn install_binary(source: &Path, destination: &Path) {
    fs::copy(source, destination)
        .unwrap_or_else(|error| panic!("failed to copy `{}`: {error}", source.display()));
    fs::set_permissions(destination, fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|error| panic!("failed to set permissions: {error}"));
}

fn plutil_replace(plist: &Path, key: &str, value: &str) {
    cmd::run(Command::new("plutil").args(["-replace", key, "-string", value]).arg(plist));
}
