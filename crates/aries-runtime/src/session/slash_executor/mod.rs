use aries_extension::command::CommandDefinition;
use aries_extension::skill::SkillDefinition;
use aries_extension::uri::path_to_uri;

use crate::context::compaction::{CompactionError, ContextCompactor};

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
            "compact" => {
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
                    && let Some(prompt) = render_skill_prompt(skill, args).await
                {
                    return SlashCommandOutcome::replace_prompt(prompt);
                }

                SlashCommandOutcome::pass_through()
            },
        }
    }
}

async fn render_skill_prompt(skill: &SkillDefinition, args: impl AsRef<str>) -> Option<String> {
    let args = args.as_ref();

    let dir = skill.location.parent()?;

    let skill_dir = dir.display().to_string();
    let body = shellexpand::env_with_context_no_errors(&skill.body, |name| match name {
        "ARGUMENTS" => Some(args),
        "SKILL_DIR" => Some(skill_dir.as_str()),
        _ => None,
    })
    .into_owned();

    let files = aries_extension::walk_dir(dir, true, true).unwrap_or_default();
    let files = files
        .into_iter()
        .filter(|f| f.is_file())
        .map(|f| format!("<file>{}</file>", f.display()))
        .collect::<Vec<_>>();

    let mut lines = vec![
        format!(r#"<skill_content name="{}">"#, skill.frontmatter.name),
        format!("# Skill: {}", skill.frontmatter.name),
        body,
        format!("Base directory for this skill: {}", path_to_uri(dir).await),
        "Relative paths in this skill (e.g., scripts/, reference/) are relative to this base directory."
            .to_owned(),
    ];

    if !skill.frontmatter.allowed_tools.is_empty() {
        lines.push(format!(
            "Allowed tools for this skill: {}",
            skill.frontmatter.allowed_tools.as_slice().join(", ")
        ));
    }

    lines.extend([
        "<skill_files>".to_owned(),
        files.join("\n"),
        "</skill_files>".to_owned(),
        "</skill_content>".to_owned(),
    ]);

    Some(lines.join("\n"))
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
