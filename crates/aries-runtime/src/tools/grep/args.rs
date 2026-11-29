use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct GrepArgs {
    pub pattern: String,
    pub path: Option<PathBuf>,

    #[serde(default)]
    pub globs: Vec<String>,

    #[serde(default)]
    pub output_mode: OutputMode,

    #[serde(default)]
    pub case: CaseMode,

    #[serde(default)]
    pub boundary: Option<BoundaryMode>,

    #[serde(default)]
    pub fixed_strings: bool,

    #[serde(default = "default_true")]
    pub show_line_numbers: bool,

    #[serde(default)]
    pub context: usize,

    pub max_count: Option<usize>,

    #[serde(default)]
    pub hidden: bool,

    #[serde(default = "default_true")]
    pub respect_ignore: bool,

    #[serde(default = "default_max_results")]
    pub max_results: usize,
}

impl GrepArgs {
    pub fn title(&self) -> String {
        let mut title = format!("Search for {}", self.pattern);
        match &self.path {
            Some(path) => title.push_str(&format!(" in {}", path.display())),
            None => title.push_str(" in files"),
        }
        if !self.globs.is_empty() {
            title.push_str(&format!(" matching {}", self.globs.join(", ")));
        }
        title
    }

    pub fn render_args(
        raw: impl AsRef<str>,
    ) -> Result<(String, Option<String>), serde_json::Error> {
        let args: Self = serde_json::from_str(raw.as_ref())?;

        let mut first = args.pattern;
        if let Some(path) = args.path {
            first.push_str(&format!(", path = {}", path.display()));
        }
        if !args.globs.is_empty() {
            first.push_str(&format!(", globs = {}", args.globs.join(", ")));
        }

        Ok((first, None))
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum OutputMode {
    Content,
    #[default]
    FilesWithMatches,
    Count,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CaseMode {
    #[default]
    Sensitive,
    Insensitive,
    Smart,
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BoundaryMode {
    Word,
    Line,
}

fn default_true() -> bool {
    true
}

fn default_max_results() -> usize {
    1000
}
