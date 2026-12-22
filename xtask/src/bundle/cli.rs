use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bundle::archive;
use crate::cmd;
use crate::temp::TempDir;

pub fn bundle_cli(
    workspace_root: impl AsRef<Path>,
    target_triple: Option<&str>,
    output: Option<&Path>,
) {
    let root = workspace_root.as_ref();

    let mut build_args = vec!["build", "--release", "--locked"];
    if let Some(triple) = target_triple {
        build_args.extend(["--target", triple]);
    }
    build_args.extend(["-p", "aries-cli"]);
    cmd::run(Command::new("cargo").args(build_args).current_dir(root));

    let release_directory = crate::target_directory(root, target_triple).join("release");
    let windows = target_triple.map(is_windows_triple).unwrap_or_else(cfg_windows);
    let binary_name = if windows { "aries.exe" } else { "aries" };
    let binary = release_directory.join(binary_name);

    let archive = match output {
        Some(path) => path.to_path_buf(),
        None => default_archive(root, target_triple, windows),
    };

    let bundle_directory = crate::target_directory(root, target_triple).join("bundle");
    std::fs::create_dir_all(&bundle_directory).expect("failed to create bundle directory");
    let stage = TempDir::create(&bundle_directory, ".cli.");
    let staged_binary = stage.path().join(binary_name);
    std::fs::copy(&binary, &staged_binary)
        .unwrap_or_else(|error| panic!("failed to copy CLI binary: {error}"));

    if !windows {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&staged_binary, std::fs::Permissions::from_mode(0o755))
                .expect("failed to set CLI binary permissions");
        }
    }

    if archive::is_zip(&archive) {
        archive::create_zip(&archive, stage.path(), &[binary_name]);
    } else {
        archive::create_tar_gz(&archive, stage.path(), &[binary_name]);
    }

    println!("Bundle: {}", archive.display());
}

fn default_archive(root: &Path, target_triple: Option<&str>, windows: bool) -> PathBuf {
    let arch =
        target_triple.map(str::to_owned).unwrap_or_else(|| std::env::consts::ARCH.to_owned());
    let extension = if windows { "zip" } else { "tar.gz" };
    crate::target_directory(root, target_triple).join("bundle").join(format!(
        "aries-{}-{}.{}",
        crate::bundle::VERSION,
        arch,
        extension
    ))
}

fn is_windows_triple(triple: &str) -> bool {
    triple.contains("windows")
}

fn cfg_windows() -> bool {
    cfg!(target_os = "windows")
}
