mod args;
mod driver;
mod error;
mod output;
#[cfg(test)]
mod tests;

use rig::tool::{Tool, ToolContext};
use serde_json::Value;

pub use self::args::GlobArgs;
pub use self::error::GlobError;
pub use self::output::GlobOutput;

pub const NAME: &str = "Glob";

pub struct GlobTool {
    ctx: crate::tools::context::ToolContext,
}

impl GlobTool {
    pub fn new(ctx: crate::tools::context::ToolContext) -> Self {
        Self { ctx }
    }
}

impl Tool for GlobTool {
    const NAME: &'static str = NAME;
    type Args = GlobArgs;
    type Output = GlobOutput;
    type Error = GlobError;

    fn description(&self) -> String {
        include_str!("description.md").to_owned()
    }

    fn parameters(&self) -> Value {
        serde_json::json!({
            "type": "object",
            "properties": {
                "pattern": {
                    "type": "string",
                    "description": "Glob pattern, like fd -g. Matched against the file name by default, so *.rs matches .rs files at any depth; set full_path to match the whole path instead. Case-sensitive only when the pattern contains an uppercase letter. An empty pattern matches every file."
                },
                "base_dir": {
                    "type": "string",
                    "description": "Directory to search recursively, like fd's search path. Defaults to the current working directory; relative directories resolve from there."
                },
                "full_path": {
                    "type": "boolean",
                    "description": "Match the pattern against the whole path instead of the file name, like fd --full-path. The path is absolute, so patterns need a ** prefix, like **/src/**/*.ts. Defaults to false."
                },
                "hidden": {
                    "type": "boolean",
                    "description": "Include hidden files and directories, like fd -H. Defaults to false; ignore rules still apply."
                },
                "respect_ignore": {
                    "type": "boolean",
                    "description": "Honor .gitignore, .fdignore and other ignore files, like fd without --no-ignore. Defaults to true; independent of hidden-file filtering."
                },
                "limit": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "Maximum number of matching files to return, like fd --max-results. Defaults to 100; 0 is unlimited; exceeding it sets truncated."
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
            .map_err(GlobError::task)?
    }
}
