mod args;
mod error;
mod output;
#[cfg(test)]
mod tests;

use aries_extension::skill::SkillDefinition;
use itertools::Itertools;
use rig::tool::{Tool, ToolContext};
use serde_json::Value;

pub use self::args::SkillArgs;
pub use self::error::SkillError;
pub use self::output::{SkillMetadata, SkillOutput};

pub const NAME: &str = "Skill";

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
                    "description": "Optional arguments for the skill. Replaces $ARGUMENTS or zero-based placeholders like $ARGUMENTS[0] and $0. Appended if there is no argument placeholder."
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

        let output = skill
            .render(args.args.as_deref().unwrap_or_default())
            .await
            .map_err(SkillError::load)?;

        Ok(SkillOutput::new(output, SkillMetadata::new(args.name, dir)))
    }
}
