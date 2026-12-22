use std::path::{Path, PathBuf};
use std::process::Command;

use crate::cmd;
use crate::temp::TempDir;

const PACKAGE_NAME: &str = "aries-desktop";

pub fn build_release(root: &Path, target_triple: Option<&str>) -> PathBuf {
    let mut build_args = vec!["build", "--release", "--locked"];
    if let Some(triple) = target_triple {
        build_args.extend(["--target", triple]);
    }
    build_args.extend(["-p", "aries-cli", "-p", "aries-desktop"]);
    cmd::run(Command::new("cargo").args(build_args).current_dir(root));

    crate::target_directory(root, target_triple).join("release")
}

pub fn desktop_entry(exec: &str, working_directory: Option<&str>) -> String {
    let path_line =
        working_directory.map(|directory| format!("Path={directory}\n")).unwrap_or_default();

    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=Aries Desktop\n\
         Comment=AI coding assistant\n\
         Exec={exec}\n\
         {path_line}\
         Terminal=false\n\
         Categories=Development;IDE;\n\
         StartupWMClass=aries-desktop\n"
    )
}

pub fn bundle(
    workspace_root: impl AsRef<Path>,
    target_triple: Option<&str>,
    output: Option<&Path>,
) {
    let root = workspace_root.as_ref();
    let release_directory = build_release(root, target_triple);

    let bundle_directory = crate::target_directory(root, target_triple).join("bundle");
    std::fs::create_dir_all(&bundle_directory).expect("failed to create bundle directory");

    let archive_path = match output {
        Some(path) => ensure_tar_gz(path),
        None => {
            let arch = target_triple
                .map(str::to_owned)
                .unwrap_or_else(|| std::env::consts::ARCH.to_owned());
            bundle_directory
                .join(format!("{PACKAGE_NAME}-{}-{arch}.tar.gz", crate::bundle::VERSION))
        },
    };
    if let Some(parent) = archive_path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).expect("failed to create archive output directory");
    }

    let stage = TempDir::create(&bundle_directory, ".pkg.");
    let package_directory = stage.path().join(PACKAGE_NAME);
    std::fs::create_dir_all(&package_directory)
        .expect("failed to create package staging directory");

    copy_binary(&release_directory.join("aries"), &package_directory.join("aries"));
    copy_binary(&release_directory.join("aries-desktop"), &package_directory.join("aries-desktop"));
    std::fs::write(
        package_directory.join(format!("{PACKAGE_NAME}.desktop")),
        desktop_entry(PACKAGE_NAME, None),
    )
    .expect("failed to write .desktop entry");

    cmd::run(
        Command::new("tar")
            .args(["-czf"])
            .arg(&archive_path)
            .args(["-C"])
            .arg(stage.path())
            .arg(PACKAGE_NAME),
    );

    println!("Bundle: {}", archive_path.display());
}

fn copy_binary(source: &Path, destination: &Path) {
    std::fs::copy(source, destination)
        .unwrap_or_else(|error| panic!("failed to copy `{}`: {error}", source.display()));
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(destination, std::fs::Permissions::from_mode(0o755)).unwrap_or_else(
        |error| panic!("failed to set permissions on `{}`: {error}", destination.display()),
    );
}

fn ensure_tar_gz(path: &Path) -> PathBuf {
    let has_tar_gz = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.ends_with(".tar.gz"));

    if has_tar_gz {
        path.to_path_buf()
    } else {
        let mut file_name = path.as_os_str().to_owned();
        file_name.push(".tar.gz");
        PathBuf::from(file_name)
    }
}
