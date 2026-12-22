use std::path::Path;
use std::process::Command;

use crate::cmd;

pub fn ensure_output_parent(archive: &Path) {
    if let Some(parent) = archive.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).expect("failed to create archive output directory");
    }
}

pub fn is_zip(archive: &Path) -> bool {
    archive
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"))
}

pub fn create_tar_gz(archive: &Path, stage: &Path, entries: &[&str]) {
    ensure_output_parent(archive);
    let mut command = Command::new("tar");
    command.args(["-czf"]).arg(archive).args(["-C"]).arg(stage);
    for entry in entries {
        command.arg(entry);
    }
    cmd::run(&mut command);
}

pub fn create_zip(archive: &Path, stage: &Path, entries: &[&str]) {
    ensure_output_parent(archive);
    let mut command = Command::new("tar");
    command.args(["-a", "-cf"]).arg(archive).args(["-C"]).arg(stage);
    for entry in entries {
        command.arg(entry);
    }
    cmd::run(&mut command);
}
