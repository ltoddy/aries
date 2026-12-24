use std::cmp::Ordering;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cmd;
use crate::temp::TempDir;

pub const APP_NAME: &str = "Aries Desktop.app";
const BUNDLE_DIRECTORY: &str = "bundle";
const MACOS_DIRECTORY: &str = "MacOS";
const RESOURCES_DIRECTORY: &str = "Resources";

pub fn bundle(
    workspace_root: impl AsRef<Path>,
    target_triple: Option<&str>,
    output: Option<&Path>,
) {
    let workspace_root = workspace_root.as_ref();
    let app_bundle = assemble_app_bundle(workspace_root, target_triple);

    let bundle_directory =
        crate::target_directory(workspace_root, target_triple).join(BUNDLE_DIRECTORY);
    let dmg_path = match output {
        Some(path) => ensure_dmg_extension(path),
        None => bundle_directory.join(format!("Aries-Desktop-{}.dmg", crate::bundle::VERSION)),
    };

    create_dmg(&app_bundle, &bundle_directory, &dmg_path);
    println!("DMG: {}", dmg_path.display());
}

pub fn assemble_app_bundle(
    workspace_root: impl AsRef<Path>,
    target_triple: Option<&str>,
) -> PathBuf {
    let workspace_root = workspace_root.as_ref();

    let mut build_args = vec!["build", "--release", "--locked"];
    if let Some(triple) = target_triple {
        build_args.extend(["--target", triple]);
    }
    build_args.extend(["-p", "aries-cli", "-p", "aries-desktop"]);
    cmd::run(Command::new("cargo").args(build_args).current_dir(workspace_root));

    let target_directory = crate::target_directory(workspace_root, target_triple);
    let release_directory = target_directory.join("release");
    let bundle_directory = target_directory.join(BUNDLE_DIRECTORY);
    let app_bundle = bundle_directory.join(APP_NAME);

    let contents = app_bundle.join("Contents");
    let macos_directory = contents.join(MACOS_DIRECTORY);
    let resources_directory = contents.join(RESOURCES_DIRECTORY);
    let info_plist = contents.join("Info.plist");

    if app_bundle.exists() {
        fs::remove_dir_all(&app_bundle).expect("failed to remove existing app bundle");
    }
    fs::create_dir_all(&macos_directory).expect("failed to create MacOS directory");
    fs::create_dir_all(&resources_directory).expect("failed to create Resources directory");

    copy_file(
        release_directory.join("aries-desktop"),
        macos_directory.join("aries-desktop"),
        0o755,
    );
    copy_file(release_directory.join("aries"), macos_directory.join("aries"), 0o755);
    copy_file(
        workspace_root.join("apps/aries-desktop/app-icon/aries.icns"),
        resources_directory.join("aries.icns"),
        0o644,
    );
    copy_file(workspace_root.join("apps/aries-desktop/Info.plist"), &info_plist, 0o644);

    plutil_insert_string(&info_plist, "CFBundleIconFile", "aries.icns");
    plutil_insert_string(&info_plist, "CFBundlePackageType", "APPL");
    plutil_insert_string(&info_plist, "CFBundleInfoDictionaryVersion", "6.0");
    plutil_insert_string(&info_plist, "CFBundleShortVersionString", crate::bundle::VERSION);
    plutil_insert_string(&info_plist, "CFBundleVersion", crate::bundle::VERSION);

    let minimum_version = minimum_macos_version(&[
        release_directory.join("aries-desktop"),
        release_directory.join("aries"),
    ]);
    plutil_insert_string(&info_plist, "LSMinimumSystemVersion", &minimum_version);
    plutil_insert_string(
        &info_plist,
        "LSApplicationCategoryType",
        "public.app-category.developer-tools",
    );
    plutil_insert_bool(&info_plist, "NSHighResolutionCapable", true);
    plutil_insert_bool(&info_plist, "NSSupportsAutomaticGraphicsSwitching", true);

    fs::write(contents.join("PkgInfo"), b"APPL????").expect("failed to write PkgInfo");

    cmd::run(Command::new("plutil").args(["-lint"]).arg(&info_plist));

    let bundled_cli = macos_directory.join("aries");
    cmd::run(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&bundled_cli));
    cmd::run(Command::new("codesign").args(["--force", "--sign", "-"]).arg(&app_bundle));
    cmd::run(
        Command::new("codesign")
            .args(["--verify", "--deep", "--strict", "--verbose=2"])
            .arg(&app_bundle),
    );

    app_bundle
}

fn create_dmg(app_bundle: &Path, bundle_directory: &Path, dmg_path: &Path) {
    let output_parent = dmg_path.parent().filter(|parent| !parent.as_os_str().is_empty());
    if let Some(parent) = output_parent {
        fs::create_dir_all(parent).expect("failed to create DMG output directory");
    }

    let stage = TempDir::create(bundle_directory, ".dmg.");
    let staged_app = stage.path().join(APP_NAME);
    cmd::run(Command::new("ditto").arg(app_bundle).arg(&staged_app));
    cmd::run(
        Command::new("ln").args(["-s", "/Applications"]).arg(stage.path().join("Applications")),
    );

    cmd::run(
        Command::new("hdiutil")
            .args(["create", "-volname", "Aries Desktop", "-srcfolder"])
            .arg(stage.path())
            .args(["-fs", "HFS+", "-format", "UDZO", "-ov"])
            .arg(dmg_path),
    );
    cmd::run(Command::new("hdiutil").arg("verify").arg(dmg_path));
}

fn ensure_dmg_extension(path: &Path) -> PathBuf {
    let has_dmg = path
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("dmg"));

    if has_dmg {
        path.to_path_buf()
    } else {
        let mut file_name = path.as_os_str().to_owned();
        file_name.push(".dmg");
        PathBuf::from(file_name)
    }
}

fn copy_file(source: impl AsRef<Path>, destination: impl AsRef<Path>, mode: u32) {
    let source = source.as_ref();
    let destination = destination.as_ref();
    fs::copy(source, destination)
        .unwrap_or_else(|error| panic!("failed to copy `{}`: {error}", source.display()));
    fs::set_permissions(destination, fs::Permissions::from_mode(mode)).unwrap_or_else(|error| {
        panic!("failed to set permissions on `{}`: {error}", destination.display())
    });
}

fn plutil_insert_string(plist: impl AsRef<Path>, key: impl AsRef<str>, value: impl AsRef<str>) {
    let key = key.as_ref();
    let value = value.as_ref();
    cmd::run(Command::new("plutil").args(["-insert", key, "-string", value]).arg(plist.as_ref()));
}

fn plutil_insert_bool(plist: impl AsRef<Path>, key: impl AsRef<str>, value: bool) {
    let key = key.as_ref();
    let value = if value { "true" } else { "false" };
    cmd::run(Command::new("plutil").args(["-insert", key, "-bool", value]).arg(plist.as_ref()));
}

fn minimum_macos_version(binaries: &[impl AsRef<Path>]) -> String {
    let mut candidates = Vec::new();
    for binary in binaries {
        let output =
            cmd::output(Command::new("xcrun").args(["vtool", "-show-build"]).arg(binary.as_ref()));
        let output = String::from_utf8_lossy(&output.stdout);
        candidates.extend(extract_minimum_versions(output.as_ref()));
    }

    candidates
        .into_iter()
        .map(|raw| {
            let version = parse_version(&raw);
            (raw, version)
        })
        .max_by(|(_, left), (_, right)| compare_versions(left, right))
        .map(|(raw, _)| raw)
        .expect("could not determine minimum macOS version for the built binaries")
}

fn extract_minimum_versions(output: impl AsRef<str>) -> Vec<String> {
    let output = output.as_ref();
    let mut legacy = false;
    let mut versions = Vec::new();

    for line in output.lines() {
        let mut fields = line.split_whitespace();
        let first = fields.next();
        let second = fields.next();

        match first {
            Some("cmd") => legacy = second == Some("LC_VERSION_MIN_MACOSX"),
            Some("minos") => {
                if let Some(version) = second {
                    versions.push(version.to_owned());
                }
            },
            Some("version") if legacy => {
                if let Some(version) = second {
                    versions.push(version.to_owned());
                }
            },
            _ => {},
        }
    }

    versions
}

fn parse_version(raw: impl AsRef<str>) -> Vec<u64> {
    let raw = raw.as_ref();
    raw.split('.')
        .map(|component| {
            component
                .parse::<u64>()
                .unwrap_or_else(|_| panic!("invalid minimum macOS version component `{raw}`"))
        })
        .collect()
}

fn compare_versions(left: &[u64], right: &[u64]) -> Ordering {
    for index in 0..left.len().max(right.len()) {
        let left_component = left.get(index).copied().unwrap_or(0);
        let right_component = right.get(index).copied().unwrap_or(0);
        match left_component.cmp(&right_component) {
            Ordering::Equal => continue,
            ordering => return ordering,
        }
    }
    Ordering::Equal
}
