use aries_extension::command::CommandDefinition;
use aries_extension::skill::SkillDefinition;

use crate::context::compaction::{CompactionError, ContextCompactor};
use crate::session::list_available_commands::COMPACT;

pub struct SlashExecutor<'a> {
    commands: &'a [CommandDefinition],
    skills: &'a [SkillDefinition],
}

impl<'a> SlashExecutor<'a> {
    pub fn new(commands: &'a [CommandDefinition], skills: &'a [SkillDefinition]) -> Self {
        Self { commands, skills }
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
            COMPACT => {
                if let Err(err) = compactor.compact().await {
                    return SlashCommandOutcome::compaction_failed(err);
                };
                SlashCommandOutcome::skip_prompt()
            },
            _ => {
                if let Some(command) = self.commands.iter().find(|c| c.frontmatter.name == command)
                {
                    return SlashCommandOutcome::replace_prompt(command.expand_arguments(args));
                }

                if let Some(skill) = self.skills.iter().find(|s| s.frontmatter.name == command)
                    && let Ok(prompt) = skill.render(args).await
                {
                    return SlashCommandOutcome::replace_prompt(prompt);
                }

                SlashCommandOutcome::pass_through()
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
