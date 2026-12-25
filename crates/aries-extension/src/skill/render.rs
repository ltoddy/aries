use std::io;
use std::sync::LazyLock;

use itertools::Itertools;
use regex_lite::{Captures, Regex};

use crate::skill::SkillDefinition;
use crate::uri::path_to_uri;

static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\$ARGUMENTS\[([0-9]+)\]|\$([0-9]+)\b|\$ARGUMENTS\b|\$\{ARGUMENTS\}|\$SKILL_DIR\b|\$\{SKILL_DIR\}")
        .expect("the skill placeholder regex must be valid")
});

impl SkillDefinition {
    pub async fn render(&self, args: &str) -> io::Result<String> {
        let dir = self.location.parent().ok_or_else(|| {
            io::Error::new(io::ErrorKind::InvalidInput, "skill location has no parent directory")
        })?;
        let files = crate::walk_dir(dir, true, true)?
            .into_iter()
            .filter(|path| path.is_file())
            .sorted()
            .map(|path| format!("<file>{}</file>", path.display()))
            .join("\n");
        let body = expand_placeholders(&self.body, args, &dir.to_string_lossy());

        let name = &self.frontmatter.name;
        let mut lines = vec![
            format!(r#"<skill_content name="{name}">"#),
            format!("# Skill: {name}"),
            body,
            format!("Base directory for this skill: {}", path_to_uri(dir).await),
            "Relative paths in this skill (e.g., scripts/, reference/) are relative to this base directory."
                .to_owned(),
        ];

        if !self.frontmatter.allowed_tools.is_empty() {
            lines.push(format!(
                "Allowed tools for this skill: {}",
                self.frontmatter.allowed_tools.as_slice().join(", ")
            ));
        }

        lines.extend([
            "<skill_files>".to_owned(),
            files,
            "</skill_files>".to_owned(),
            "</skill_content>".to_owned(),
        ]);

        Ok(lines.join("\n"))
    }
}

fn expand_placeholders(body: &str, args: &str, skill_dir: &str) -> String {
    let positional = shell_words::split(args)
        .unwrap_or_else(|_| args.split_whitespace().map(str::to_owned).collect());
    let mut has_argument = false;
    let mut expanded = PLACEHOLDER
        .replace_all(body, |captures: &Captures<'_>| match &captures[0] {
            "$SKILL_DIR" | "${SKILL_DIR}" => skill_dir,
            _ => {
                has_argument = true;
                match captures.get(1).or_else(|| captures.get(2)) {
                    Some(index) => index
                        .as_str()
                        .parse::<usize>()
                        .ok()
                        .and_then(|index| positional.get(index))
                        .map_or("", String::as_str),
                    None => args,
                }
            },
        })
        .into_owned();
    if !has_argument && !args.is_empty() {
        expanded.push_str("\n\nARGUMENTS: ");
        expanded.push_str(args);
    }
    expanded
}
