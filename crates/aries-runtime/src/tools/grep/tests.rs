use std::path::PathBuf;

use super::*;

fn tool(cwd: impl Into<PathBuf>) -> GrepTool {
    let (notifier, _) = aries_communicate::Notifier::channel();
    GrepTool::new(crate::tools::context::ToolContext::new(notifier, cwd))
}

fn grep_args(pattern: &str) -> GrepArgs {
    GrepArgs {
        pattern: pattern.to_owned(),
        path: None,
        globs: Vec::new(),
        boundary: None,
        fixed_strings: false,
        output_mode: OutputMode::default(),
        case: CaseMode::Sensitive,
        show_line_numbers: true,
        context: 0,
        hidden: false,
        respect_ignore: true,
        max_count: None,
        max_results: 1000,
    }
}

#[test]
fn test_grep_args_title() {
    let args = grep_args("fn main");
    assert_eq!(args.title(), "Search for fn main in files");

    let mut args = grep_args("fn main");
    args.globs = vec!["src/**/*.rs".to_string()];
    assert_eq!(args.title(), "Search for fn main in files matching src/**/*.rs");
}

#[test]
fn test_grep_args_serde_defaults() {
    let args: GrepArgs =
        serde_json::from_str(r#"{"pattern": "foo"}"#).expect("test operation should succeed");
    assert_eq!(args.output_mode, OutputMode::FilesWithMatches);
    assert_eq!(args.case, CaseMode::Sensitive);
    assert!(args.show_line_numbers);
    assert!(!args.hidden);
    assert!(args.respect_ignore);
    assert!(args.max_count.is_none());
    assert_eq!(args.max_results, 1000);
    let serialized = serde_json::to_value(&args).expect("test operation should succeed");
    assert_eq!(serialized["context"], 0);
    assert!(serialized.get("context_before").is_none());
    assert!(serialized.get("context_after").is_none());
}

#[tokio::test]
async fn test_grep_missing_directory_is_an_error() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    let result =
        tool(tmp.path().join("missing")).call(&mut ToolContext::new(), grep_args("needle")).await;

    let error = result.expect_err("a missing search directory must not look like an empty result");
    assert!(error.to_string().contains("missing"));
}

#[tokio::test]
async fn test_grep_reports_file_search_errors() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("large.rs"), "x".repeat(11 * 1024 * 1024))
        .await
        .expect("test operation should succeed");
    let mut args = grep_args("needle");
    args.output_mode = OutputMode::Content;
    let result = tool(tmp.path()).call(&mut ToolContext::new(), args).await;

    let error = result.expect_err("exceeding the search buffer must not look like no matches");
    assert!(error.to_string().contains("large.rs"));
}

#[tokio::test]
async fn test_grep_rejects_multiline_patterns() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    tokio::fs::write(tmp.path().join("a.rs"), "first\nsecond\n")
        .await
        .expect("test operation should succeed");
    let result = tool(tmp.path()).call(&mut ToolContext::new(), grep_args(r"first\nsecond")).await;
    assert!(matches!(result, Err(GrepError::Regex { pattern: _, source: _ })));
}

#[tokio::test]
async fn test_grep_reports_invalid_patterns() {
    let tmp = tempfile::TempDir::new().expect("test operation should succeed");
    let result = tool(tmp.path()).call(&mut ToolContext::new(), grep_args("(")).await;
    assert!(matches!(result, Err(GrepError::Regex { pattern: _, source: _ })));
    let mut args = grep_args("needle");
    args.globs = vec!["[".to_owned()];
    let result = tool(tmp.path()).call(&mut ToolContext::new(), args).await;
    assert!(matches!(result, Err(GrepError::Glob { pattern: _, source: _ })));
}
