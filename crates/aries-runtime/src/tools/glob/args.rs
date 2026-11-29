use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GlobArgs {
    pub pattern: String,

    pub base_dir: Option<PathBuf>,

    #[serde(default)]
    pub full_path: bool,

    #[serde(default)]
    pub hidden: bool,

    #[serde(default = "default_respect_ignore")]
    pub respect_ignore: bool,

    #[serde(default = "default_limit")]
    pub limit: usize,
}

impl GlobArgs {
    pub fn title(&self) -> String {
        let mut title = format!("Find files matching {}", self.pattern);
        if let Some(base_dir) = &self.base_dir {
            title.push_str(&format!(" in {}", base_dir.display()));
        }
        if self.full_path {
            title.push_str(" by full path");
        }
        title
    }

    pub fn render_args(
        raw: impl AsRef<str>,
    ) -> Result<(String, Option<String>), serde_json::Error> {
        let args: Self = serde_json::from_str(raw.as_ref())?;

        let mut first = args.pattern;
        if let Some(base_dir) = args.base_dir {
            first.push_str(&format!(", base_dir = {}", base_dir.display()));
        }
        if args.full_path {
            first.push_str(", full_path = true");
        }

        Ok((first, None))
    }
}

fn default_respect_ignore() -> bool {
    true
}

fn default_limit() -> usize {
    100
}
