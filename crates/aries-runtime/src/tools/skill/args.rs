use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct SkillArgs {
    pub name: String,
    pub args: Option<String>,
}

impl SkillArgs {
    pub fn new(name: impl Into<String>, args: Option<String>) -> Self {
        let name = name.into();
        Self { name, args }
    }

    pub fn title(&self) -> String {
        format!("Load skill {}", self.name)
    }
}

impl SkillArgs {
    pub fn render_args(
        raw: impl AsRef<str>,
    ) -> Result<(String, Option<String>), serde_json::Error> {
        let args: Self = serde_json::from_str(raw.as_ref())?;
        let first = args.name;
        Ok((first, None))
    }
}
