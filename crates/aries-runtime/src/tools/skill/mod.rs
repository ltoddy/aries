mod args;
mod error;
mod output;
#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::sync::LazyLock;

use aries_extension::skill::SkillDefinition;
use aries_extension::uri::path_to_uri;
use itertools::Itertools;
use regex_lite::{NoExpand, Regex};
use rig::tool::{Tool, ToolContext};
use serde_json::Value;

pub use self::args::SkillArgs;
pub use self::error::SkillError;
pub use self::output::{SkillMetadata, SkillOutput};

pub const NAME: &str = "Skill";

static ARGUMENTS_PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\$ARGUMENTS\b|\$\{ARGUMENTS\}")
        .expect("the skill argument placeholder regex must be valid")
});

fn expand_arguments(body: &str, args: &str) -> String {
    match ARGUMENTS_PLACEHOLDER.replace_all(body, NoExpand(args)) {
        Cow::Borrowed(body) if !args.is_empty() => format!("{body}\n\nARGUMENTS: {args}"),
        body => body.into_owned(),
    }
}

pub struct SkillTool {
    skills: Vec<SkillDefinition>,
}

impl SkillTool {
    pub fn new(skills: Vec<SkillDefinition>) -> Self {
        Self { skills }
    }

    fn available_skills_display(&self) -> String {
        if self.skills.is_empty() {
            "none".to_owned()
        } else {
            self.skills.iter().map(|s| &s.frontmatter.name).join(", ")
        }
    }
}

impl Tool for SkillTool {
    const NAME: &'static str = NAME;
    type Args = SkillArgs;
    type Output = SkillOutput;
    type Error = SkillError;

    fn description(&self) -> String {
        include_str!("description.md").to_owned()
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "name": {
                    "type": "string",
                    "description": "Exact, case-sensitive skill name from available_skills, not a file path, search term or slash command."
                },
                "args": {
                    "type": "string",
                    "description": "Optional arguments for the skill. Replaces $ARGUMENTS in the skill body, or is appended if there is no placeholder."
                }
            },
            "required": ["name"]
        })
    }

    async fn call(
        &self,
        _context: &mut ToolContext,
        args: Self::Args,
    ) -> Result<Self::Output, Self::Error> {
        let available = self.available_skills_display();

        let skill = self
            .skills
            .iter()
            .find(|s| s.frontmatter.name == args.name)
            .ok_or_else(|| SkillError::not_allowed(&args.name, &available))?;

        let dir =
            skill.location.parent().ok_or_else(|| SkillError::not_found(&args.name, &available))?;

        let entries = aries_extension::walk_dir(dir, true, true)?;
        let files = entries
            .iter()
            .filter(|e| e.is_file())
            .map(|f| format!("<file>{}</file>", f.display()))
            .join("\n");

        let mut lines = vec![
            format!(r#"<skill_content name="{}">"#, skill.frontmatter.name),
            format!("# Skill: {}", skill.frontmatter.name),
            expand_arguments(&skill.body, args.args.as_deref().unwrap_or_default()),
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
            files,
            "</skill_files>".to_owned(),
            "</skill_content>".to_owned(),
        ]);

        let output = lines.join("\n");

        Ok(SkillOutput::new(output, SkillMetadata::new(args.name, dir)))
    }
}
