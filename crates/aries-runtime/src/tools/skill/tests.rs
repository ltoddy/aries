// This file contains tests generated with AI assistance.

use std::fs;

use aries_extension::skill::{Frontmatter as SkillFrontmatter, SkillDefinition};
use rig::tool::{Tool, ToolContext};
use tempfile::TempDir;

use super::*;

#[tokio::test]
async fn test_args_title() {
    let args: SkillArgs = serde_json::from_str(r#"{"name":"test-skill"}"#)
        .expect("a skill name alone should be accepted");
    assert_eq!(args.title(), "Load skill test-skill");
    assert!(args.args.is_none());
}

/// 构造一个位于临时目录中的技能：`<tmp>/<name>/SKILL.md`。
fn make_skill(
    tmp: &TempDir,
    name: &str,
    frontmatter: SkillFrontmatter,
    body: &str,
) -> SkillDefinition {
    let dir = tmp.path().join(name);
    fs::create_dir_all(&dir).expect("test operation should succeed");
    let location = dir.join("SKILL.md");
    fs::write(&location, body).expect("test operation should succeed");

    SkillDefinition::new(location, frontmatter, body)
}

#[tokio::test]
async fn test_call_loads_skill() {
    let tmp = TempDir::new().expect("test operation should succeed");
    let skill = make_skill(
        &tmp,
        "commit",
        SkillFrontmatter::new("commit", "desc"),
        concat!(
            "Commit $ARGUMENTS and ${ARGUMENTS}. ",
            "First: $ARGUMENTS[0]; second: $1; missing: $2. ",
            "Directory: ${SKILL_DIR} ($SKILL_DIR).",
        ),
    );
    let dir = tmp.path().join("commit");
    let dir = dir.display();
    let mut context = ToolContext::new();
    let tool = SkillTool::new(vec![skill]);

    let output = tool
        .call(&mut context, SkillArgs::new("commit", Some(r#"$1 "final draft""#.to_owned())))
        .await
        .expect("test operation should succeed");
    assert_eq!(output.metadata.name, "commit");
    assert!(output.output.contains("<skill_content name=\"commit\">"));
    assert!(output.output.contains("# Skill: commit"));
    assert!(output.output.contains(r#"Commit $1 "final draft" and $1 "final draft"."#));
    assert!(output.output.contains("First: $1; second: final draft; missing: ."));
    assert!(output.output.contains(&format!("Directory: {dir} ({dir}).")));
    assert!(!output.output.contains("ARGUMENTS:"));
}

#[tokio::test]
async fn test_call_rejects_unknown_skill() {
    let tmp = TempDir::new().expect("test operation should succeed");
    let skill = make_skill(&tmp, "commit", SkillFrontmatter::new("commit", "desc"), "skill body");
    let mut context = ToolContext::new();
    let tool = SkillTool::new(vec![skill]);

    let err = tool.call(&mut context, SkillArgs::new("nope", None)).await.unwrap_err();
    assert!(matches!(err, SkillError::NotAllowed { name: _, available: _ }));
}

#[tokio::test]
async fn test_call_omits_allowed_tools_when_absent() {
    let tmp = TempDir::new().expect("test operation should succeed");
    let skill = make_skill(&tmp, "commit", SkillFrontmatter::new("commit", "desc"), "skill body");
    let mut context = ToolContext::new();
    let tool = SkillTool::new(vec![skill]);

    let output = tool
        .call(&mut context, SkillArgs::new("commit", Some("draft".to_owned())))
        .await
        .expect("test operation should succeed");
    assert!(!output.output.contains("Allowed tools for this skill"));
    assert!(output.output.contains("skill body\n\nARGUMENTS: draft"));
}
