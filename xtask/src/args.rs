use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "xtask", about = "Aries build and install tasks")]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<Task>,
}

#[derive(Subcommand)]
pub enum Task {
    #[command(about = "Build and install Aries (defaults to both CLI and Desktop)")]
    Install {
        #[command(subcommand)]
        target: Option<InstallTarget>,
    },
    #[command(about = "Build and package a distributable artifact")]
    Bundle {
        #[command(subcommand)]
        kind: BundleKind,
    },
    #[command(about = "Build and launch the Desktop app in debug mode")]
    Dev,
}

#[derive(Subcommand)]
pub enum InstallTarget {
    #[command(about = "Install the aries CLI")]
    Cli,
    #[command(about = "Build and install the Desktop app")]
    Desktop,
}

#[derive(clap::Args)]
pub struct BundleOptions {
    #[arg(long = "target")]
    pub target_triple: Option<String>,
    #[arg(long)]
    pub output: Option<PathBuf>,
}

#[derive(Subcommand)]
pub enum BundleKind {
    #[command(about = "Build and package the aries CLI (tar.gz on unix, zip on Windows)")]
    Cli {
        #[command(flatten)]
        options: BundleOptions,
    },
    #[command(
        about = "Build and package the Desktop app (DMG on macOS, tar.gz on Linux, zip on Windows)"
    )]
    Desktop {
        #[command(flatten)]
        options: BundleOptions,
    },
}
