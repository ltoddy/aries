use aries_extension::command::CommandDefinition;

use crate::context::compaction::{CompactionError, ContextCompactor};

pub struct SlashExecutor<'a> {
    commands: &'a [CommandDefinition],
}

impl<'a> SlashExecutor<'a> {
    pub fn new(commands: &'a [CommandDefinition]) -> Self {
        Self { commands }
    }

    pub async fn execute(
        &self,
        input: impl AsRef<str>,
        compactor: &mut ContextCompactor,
    ) -> SlashCommandOutcome {
        let input = input.as_ref();
        let input = input.trim();

        let (command, args) = if let Some((first, rest)) = input.split_once(' ') {
            (first, rest)
        } else {
            (input, "")
        };

        match command {
            "compact" => {
                if let Err(err) = compactor.compact().await {
                    return SlashCommandOutcome::compaction_failed(err);
                };
                SlashCommandOutcome::skip_prompt()
            },
            _ => {
                let Some(command) = self.commands.iter().find(|c| c.frontmatter.name == command)
                else {
                    return SlashCommandOutcome::pass_through();
                };
                let prompt = command.expand_arguments(args);
                SlashCommandOutcome::replace_prompt(prompt)
            },
        }
    }
}

#[derive(Clone, Debug)]
pub enum SlashCommandOutcome {
    PassThrough,
    ReplacePrompt(String),
    SkipPrompt,
    CompactionFailed(CompactionError),
}

impl SlashCommandOutcome {
    fn pass_through() -> Self {
        Self::PassThrough
    }

    fn replace_prompt(prompt: impl Into<String>) -> Self {
        let prompt = prompt.into();
        Self::ReplacePrompt(prompt)
    }

    fn skip_prompt() -> Self {
        Self::SkipPrompt
    }

    fn compaction_failed(e: CompactionError) -> Self {
        Self::CompactionFailed(e)
    }
}
