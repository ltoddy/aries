pub mod acp;
pub mod gc;
pub mod model;
pub mod prompt;
pub mod session;
pub mod setup;
pub mod stats;

use clap::{Parser, Subcommand};

use crate::cli::acp::AcpArgs;
use crate::cli::model::ModelCommand;
use crate::cli::prompt::PromptArgs;
use crate::cli::session::SessionCommand;
use crate::cli::stats::StatsCommand;

#[derive(Parser, Debug, Clone)]
#[command(name = "aries", version, about = "Aries: your terminal AI assistant")]
pub struct Args {
    #[command(subcommand)]
    pub command: Option<Subcommands>,
}

#[derive(Subcommand, Debug, Clone)]
pub enum Subcommands {
    #[command(about = "Start an Agent Communication Protocol (ACP) server")]
    Acp(AcpArgs),
    #[command(about = "Garbage collect stale database records")]
    Gc,
    #[command(about = "Manage AI model configurations")]
    Model {
        #[command(subcommand)]
        command: ModelCommand,
    },
    #[command(about = "Send a one-shot prompt to the AI")]
    Prompt(PromptArgs),
    #[command(about = "Manage chat sessions")]
    Session {
        #[command(subcommand)]
        command: SessionCommand,
    },
    #[command(about = "Initialize or update Aries configuration")]
    Setup,
    Stats {
        #[command(subcommand)]
        command: StatsCommand,
    },
}
