use std::path::{Path, PathBuf};

use clap::{CommandFactory, Parser};

mod args;
mod bundle;
mod cmd;
mod dev;
mod install;
mod temp;

use crate::args::{Args, BundleKind, InstallTarget, Task};

fn main() {
    let args = Args::parse();
    let workspace_root = workspace_root();

    match args.command {
        None => Args::command().print_help().expect("failed to print help to stdout"),
        Some(Task::Install { target }) => match target {
            None => install::install_all(&workspace_root),
            Some(InstallTarget::Cli) => install::cli::install(&workspace_root),
            Some(InstallTarget::Desktop) => install::desktop::install(&workspace_root),
        },
        Some(Task::Bundle { kind }) => match kind {
            BundleKind::Cli { options } => bundle::cli::bundle_cli(
                &workspace_root,
                options.target_triple.as_deref(),
                options.output.as_deref(),
            ),
            BundleKind::Desktop { options } => bundle::desktop::bundle(
                &workspace_root,
                options.target_triple.as_deref(),
                options.output.as_deref(),
            ),
        },
        Some(Task::Dev) => dev::dev(&workspace_root),
    }
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .map(Path::to_path_buf)
        .expect("xtask manifest directory must have a parent")
}

pub fn target_directory(workspace_root: impl AsRef<Path>, target_triple: Option<&str>) -> PathBuf {
    let workspace_root = workspace_root.as_ref();
    let base = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| workspace_root.join("target"));

    match target_triple {
        Some(triple) => base.join(triple),
        None => base,
    }
}
