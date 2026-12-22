use std::path::{Path, PathBuf};
use std::process::Command;

use crate::bundle::archive;
use crate::cmd;
use crate::temp::TempDir;

pub const DESKTOP_BINARY: &str = "aries-desktop.exe";
pub const CLI_BINARY: &str = "aries.exe";

pub fn build_release(root: &Path, target_triple: Option<&str>) -> PathBuf {
    let mut build_args = vec!["build", "--release", "--locked"];
    if let Some(triple) = target_triple {
        build_args.extend(["--target", triple]);
    }
    build_args.extend(["-p", "aries-cli", "-p", "aries-desktop"]);
    cmd::run(Command::new("cargo").args(build_args).current_dir(root));

    crate::target_directory(root, target_triple).join("release")
}

pub fn bundle(
    workspace_root: impl AsRef<Path>,
    target_triple: Option<&str>,
    output: Option<&Path>,
) {
    let root = workspace_root.as_ref();
    let release_directory = build_release(root, target_triple);

    let archive = match output {
        Some(path) => path.to_path_buf(),
        None => {
            let arch = target_triple
                .map(str::to_owned)
                .unwrap_or_else(|| std::env::consts::ARCH.to_owned());
            crate::target_directory(root, target_triple)
                .join("bundle")
                .join(format!("aries-desktop-{}-{arch}.zip", crate::bundle::VERSION))
        },
    };

    let bundle_directory = crate::target_directory(root, target_triple).join("bundle");
    std::fs::create_dir_all(&bundle_directory).expect("failed to create bundle directory");
    let stage = TempDir::create(&bundle_directory, ".desktop.");

    copy_binary(&release_directory.join(DESKTOP_BINARY), &stage.path().join(DESKTOP_BINARY));
    copy_binary(&release_directory.join(CLI_BINARY), &stage.path().join(CLI_BINARY));

    archive::create_zip(&archive, stage.path(), &[DESKTOP_BINARY, CLI_BINARY]);

    println!("Bundle: {}", archive.display());
}

fn copy_binary(source: &Path, destination: &Path) {
    std::fs::copy(source, destination)
        .unwrap_or_else(|error| panic!("failed to copy `{}`: {error}", source.display()));
}
