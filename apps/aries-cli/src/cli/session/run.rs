use std::time::Instant;

use aries_extension::mcp::McpDefinition;
use aries_init::GlobalContext;
use aries_runtime::registry::SessionRegistry;
use colored::Colorize;
use rig::message::UserContent;
use rustyline::error::ReadlineError;
use tracing::info_span;

use crate::cli::session::display_elapsed;
use crate::cli::setup;
use crate::display::print_agent_event;
use crate::error::Error;
use crate::{Result, commands, input, welcome};

pub async fn execute(gctx: GlobalContext) -> Result<()> {
    let setting = setup::load_or_setup(&gctx).await?;

    let mut registry =
        SessionRegistry::new(gctx.clone(), setting).await.map_err(Error::registry)?;

    aries_logger::init(gctx.root_dir().join("logs"));

    let current_dir = gctx.current_dir();

    let session =
        registry.new_session(current_dir, McpDefinition::empty()).await.map_err(Error::registry)?;
    let session_id = session.id();
    let _session_span = info_span!("session", session_id = %session_id).entered();

    let mut reader = input::InputReader::new(gctx.root_dir()).map_err(Error::readline)?;
    let snapshot = session.snapshot().await;
    let setting = snapshot.setting();
    let model_config = setting.active_model().map_err(Error::setting)?;
    let nickname = setting.nickname();
    welcome::welcome(
        model_config.provider.as_str(),
        &model_config.model,
        session.id(),
        nickname,
        current_dir,
    )
    .await;

    let prompt = format!("{nickname} › ");
    loop {
        let readline = reader.readline(&prompt);
        match readline {
            Ok(line) => {
                reader.save_history();
                let input = line.trim();
                if input.is_empty() {
                    continue;
                }

                print!("{}: ", "Aries".magenta());
                let start = Instant::now();

                let content = vec![UserContent::text(input)];
                if let Err(err) = session
                    .prompt(content, |event| async move {
                        print_agent_event(event);
                    })
                    .await
                {
                    eprintln!("\n{}: {}", "Error".red(), err);
                    continue;
                }

                display_elapsed(start);
            },
            Err(ReadlineError::Interrupted) | Err(ReadlineError::Eof) => {
                commands::exit::exit(session.id())
            },
            Err(err) => eprintln!("Error: {:?}", err),
        }
    }
}
