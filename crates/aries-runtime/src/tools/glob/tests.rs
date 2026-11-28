use std::path::PathBuf;

use super::*;

fn tool(cwd: impl Into<PathBuf>) -> GlobTool {
    let (notifier, _) = aries_communicate::Notifier::channel();
    GlobTool::new(crate::tools::context::ToolContext::new(notifier, cwd))
}

fn glob_args(pattern: &str) -> GlobArgs {
    GlobArgs {
        pattern: pattern.to_owned(),
        base_dir: None,
        full_path: false,
        hidden: false,
        respect_ignore: true,
        limit: 100,
    }
}

#[test]
fn test_glob_args_title() {
    let args = glob_args("*.rs");
    assert_eq!(args.title(), "Find files matching *.rs");

    let mut args = glob_args("**/*.rs");
    args.full_path = true;
    assert_eq!(args.title(), "Find files matching **/*.rs by full path");
}

#[test]
fn test_glob_args_serde_defaults() {
    let args: GlobArgs =
        serde_json::from_str(r#"{"pattern": "*.rs"}"#).expect("test operation should succeed");
    assert!(!args.full_path);
    assert!(!args.hidden);
    assert!(args.respect_ignore);
    assert_eq!(args.limit, 100);
}

#[tokio::test]
async fn test_glob_finds_files() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("a.rs"), "").await.expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("a.txt"), "").await.expect("test operation should succeed");

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result =
        tool.call(&mut context, glob_args("*.rs")).await.expect("test operation should succeed");

    assert_eq!(result.files, vec![PathBuf::from("a.rs")]);
    assert!(!result.truncated);
}

#[tokio::test]
async fn test_glob_matches_name_at_any_depth() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("a.rs"), "").await.expect("test operation should succeed");
    tokio::fs::create_dir(tmp.path().join("sub")).await.expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("sub/b.rs"), "").await.expect("test operation should succeed");

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result =
        tool.call(&mut context, glob_args("*.rs")).await.expect("test operation should succeed");

    assert_eq!(result.files, vec![PathBuf::from("a.rs"), PathBuf::from("sub/b.rs")]);
}

#[tokio::test]
async fn test_glob_sorts_by_path() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("b.rs"), "").await.expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("a.rs"), "").await.expect("test operation should succeed");

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result =
        tool.call(&mut context, glob_args("*.rs")).await.expect("test operation should succeed");

    assert_eq!(result.files, vec![PathBuf::from("a.rs"), PathBuf::from("b.rs")]);
}

#[tokio::test]
async fn test_glob_full_path_matches_whole_path() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::create_dir(tmp.path().join("src")).await.expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("src/a.rs"), "").await.expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("a.rs"), "").await.expect("test operation should succeed");

    let mut args = glob_args("**/src/**/*.rs");
    args.full_path = true;

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result = tool.call(&mut context, args).await.expect("test operation should succeed");

    assert_eq!(result.files, vec![PathBuf::from("src/a.rs")]);
}

#[tokio::test]
async fn test_glob_pattern_with_separator_requires_full_path() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let error = tool.call(&mut context, glob_args("src/*.rs")).await.expect_err("expected error");

    assert!(matches!(error, GlobError::PatternIsPath { .. }));
}

#[tokio::test]
async fn test_glob_truncates_over_limit() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    for index in 0..110 {
        tokio::fs::write(tmp.path().join(format!("f{index}.rs")), "")
            .await
            .expect("test operation should succeed");
    }

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result =
        tool.call(&mut context, glob_args("*.rs")).await.expect("test operation should succeed");

    assert_eq!(result.files.len(), 100);
    assert!(result.truncated);
}

#[tokio::test]
async fn test_glob_zero_limit_is_unlimited() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    for index in 0..110 {
        tokio::fs::write(tmp.path().join(format!("f{index}.rs")), "")
            .await
            .expect("test operation should succeed");
    }

    let mut args = glob_args("*.rs");
    args.limit = 0;

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result = tool.call(&mut context, args).await.expect("test operation should succeed");

    assert_eq!(result.files.len(), 110);
    assert!(!result.truncated);
}

#[tokio::test]
async fn test_glob_relative_base_dir_resolves_against_tool_cwd() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::create_dir(tmp.path().join("only_in_session"))
        .await
        .expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("only_in_session/marker.rs"), "")
        .await
        .expect("test operation should succeed");

    let mut args = glob_args("*.rs");
    args.base_dir = Some(PathBuf::from("only_in_session"));

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result = tool.call(&mut context, args).await.expect("test operation should succeed");

    assert_eq!(result.files, vec![PathBuf::from("only_in_session/marker.rs")]);
}

#[tokio::test]
async fn test_glob_missing_base_dir_is_an_error() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");

    let mut args = glob_args("*.rs");
    args.base_dir = Some(PathBuf::from("missing"));

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let error = tool.call(&mut context, args).await.expect_err("expected error");

    assert!(matches!(error, GlobError::NotADirectory { .. }));
}

#[tokio::test]
async fn test_glob_no_files_found() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("a.txt"), "").await.expect("test operation should succeed");

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result =
        tool.call(&mut context, glob_args("*.rs")).await.expect("test operation should succeed");
    assert!(result.files.is_empty());

    let raw = serde_json::to_value(&result).expect("test operation should succeed");
    assert_eq!(
        GlobOutput::render_output(raw).expect("test operation should succeed"),
        "No files found"
    );
}

#[tokio::test]
async fn test_glob_hidden_files() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join(".hidden.rs"), "")
        .await
        .expect("test operation should succeed");

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());

    let default_result =
        tool.call(&mut context, glob_args("*.rs")).await.expect("test operation should succeed");
    assert!(default_result.files.is_empty());

    let mut args = glob_args("*.rs");
    args.hidden = true;
    let hidden_result = tool.call(&mut context, args).await.expect("test operation should succeed");
    assert_eq!(hidden_result.files, vec![PathBuf::from(".hidden.rs")]);
}

#[tokio::test]
async fn test_glob_dot_pattern_requires_hidden() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join(".gitignore"), "")
        .await
        .expect("test operation should succeed");

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let error = tool.call(&mut context, glob_args(".gitignore")).await.expect_err("expected error");

    assert!(matches!(error, GlobError::HiddenPattern { .. }));
}

#[tokio::test]
async fn test_glob_empty_pattern_matches_every_file() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("a.rs"), "").await.expect("test operation should succeed");
    tokio::fs::create_dir(tmp.path().join("sub")).await.expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("sub/b.txt"), "")
        .await
        .expect("test operation should succeed");

    let mut context = ToolContext::new();
    let tool = tool(tmp.path());
    let result =
        tool.call(&mut context, glob_args("")).await.expect("test operation should succeed");

    assert_eq!(result.files, vec![PathBuf::from("a.rs"), PathBuf::from("sub/b.txt")]);
}
