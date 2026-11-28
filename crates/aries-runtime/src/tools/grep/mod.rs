mod args;
mod driver;
mod error;
mod output;
#[cfg(test)]
mod tests;

use rig::tool::{Tool, ToolContext};
use serde_json::Value;

pub use self::args::{BoundaryMode, CaseMode, GrepArgs, OutputMode};
pub use self::error::GrepError;
pub use self::output::GrepOutput;

pub const NAME: &str = "Grep";

pub struct GrepTool {
    ctx: crate::tools::context::ToolContext,
}

impl GrepTool {
    pub fn new(ctx: crate::tools::context::ToolContext) -> Self {
        Self { ctx }
    }
}

impl Tool for GrepTool {
    const NAME: &'static str = NAME;
    type Args = GrepArgs;
    type Output = GrepOutput;
    type Error = GrepError;

    fn description(&self) -> String {
        include_str!("description.md").to_owned()
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "pattern": {
                    "type": "string",
                    "description": "Regular expression using Rust regex syntax. Escape metacharacters for literal text; multiline matches, lookaround and backreferences are unsupported."
                },
                "path": {
                    "type": "string",
                    "description": "Optional file or directory to search, relative to the current working directory; absolute paths are used as-is. Defaults to the current working directory. A file path searches only that file."
                },
                "globs": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Globs relative to the search root, like rg -g. A leading ! excludes instead of includes, e.g. [\"**/*.rs\", \"!**/target\"]. Defaults to no filtering."
                },
                "output_mode": {
                    "type": "string",
                    "enum": ["content", "files_with_matches", "count"],
                    "description": "files_with_matches (default) returns matching file paths; content returns matching lines with optional context; count returns matching-line counts per file, not occurrence counts."
                },
                "case": {
                    "type": "string",
                    "enum": ["sensitive", "insensitive", "smart"],
                    "description": "Case matching mode, like rg -s/-i/-S. smart ignores case unless the pattern has an uppercase letter. Defaults to sensitive."
                },
                "boundary": {
                    "type": "string",
                    "enum": ["word", "line"],
                    "description": "Require matches on word boundaries (rg -w) or whole lines (rg -x). Defaults to no boundary."
                },
                "fixed_strings": {
                    "type": "boolean",
                    "description": "Treat the pattern as a literal string instead of a regular expression, like rg -F. Defaults to false."
                },
                "show_line_numbers": {
                    "type": "boolean",
                    "description": "Include 1-based line numbers in content output. Defaults to true; ignored in other modes."
                },
                "context": {
                    "type": "integer",
                    "minimum": 0,
                    "default": 0,
                    "description": "Lines before and after each match in content mode; ignored in other modes and excluded from max_count."
                },
                "hidden": {
                    "type": "boolean",
                    "description": "Include hidden files and directories. Defaults to false; ignore rules still apply."
                },
                "respect_ignore": {
                    "type": "boolean",
                    "description": "Honor .gitignore and other ignore rules. Defaults to true; independent of hidden-file filtering."
                },
                "max_count": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "Maximum matching lines per file, like rg -m. Unlimited when omitted."
                },
                "max_results": {
                    "type": "integer",
                    "description": "Hard cap on total collected lines, or on files in files_with_matches mode. Defaults to 1000; 0 is unlimited; exceeded output sets truncated."
                }
            },
            "required": ["pattern"]
        })
    }

    async fn call(
        &self,
        _context: &mut ToolContext,
        args: Self::Args,
    ) -> Result<Self::Output, Self::Error> {
        let cwd = self.ctx.cwd();
        tokio::task::spawn_blocking(move || driver::run(&cwd, &args))
            .await
            .map_err(GrepError::task)?
    }
}
