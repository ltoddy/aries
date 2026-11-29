// This file contains tests generated with AI assistance.

use std::path::PathBuf;

use serde_json::Value;

use crate::document::{DocumentError, FrontmatterDocument};
use crate::path_to_slug;
use crate::walk::{walk_dir, walk_dirs};

async fn write_document(content: &str) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let file_path = dir.path().join("document.md");
    tokio::fs::write(&file_path, content).await.unwrap();
    (dir, file_path)
}

#[tokio::test]
async fn reads_frontmatter_document() {
    let (_dir, file_path) = write_document("---\nname: test\n---\nbody").await;

    let document = FrontmatterDocument::<Value>::read(&file_path).await.unwrap();

    assert_eq!(document.frontmatter["name"], "test");
    assert_eq!(document.body, "body");
}

#[test]
fn walk_dir_returns_direct_children_when_not_recursive() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("file.txt"), "content").unwrap();
    std::fs::create_dir(root.join("nested")).unwrap();
    std::fs::write(root.join("nested").join("child.txt"), "content").unwrap();

    let entries = walk_dir(root, false, false).unwrap();

    assert!(entries.contains(&root.join("file.txt")));
    assert!(entries.contains(&root.join("nested")));
    assert!(!entries.contains(&root.join("nested").join("child.txt")));
}

#[test]
fn walk_dir_returns_descendants_when_recursive() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::create_dir(root.join("nested")).unwrap();
    std::fs::write(root.join("nested").join("child.txt"), "content").unwrap();

    let entries = walk_dir(root, true, false).unwrap();

    assert!(entries.contains(&root.join("nested")));
    assert!(entries.contains(&root.join("nested").join("child.txt")));
}

#[test]
fn walk_dir_respects_hidden_filter() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    std::fs::write(root.join("visible.txt"), "content").unwrap();
    std::fs::write(root.join(".hidden.txt"), "content").unwrap();

    let all_entries = walk_dir(root, false, false).unwrap();
    let visible_entries = walk_dir(root, false, true).unwrap();

    assert!(all_entries.contains(&root.join("visible.txt")));
    assert!(all_entries.contains(&root.join(".hidden.txt")));
    assert!(visible_entries.contains(&root.join("visible.txt")));
    assert!(!visible_entries.contains(&root.join(".hidden.txt")));
}

#[test]
fn walk_dir_errors_for_non_directory_root() {
    let dir = tempfile::tempdir().unwrap();
    let file_path = dir.path().join("file.txt");
    std::fs::write(&file_path, "content").unwrap();

    let result = walk_dir(&file_path, false, false);

    assert!(result.is_err());
}

#[test]
fn walk_dirs_skips_non_directory_roots() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("root");
    std::fs::create_dir(&root).unwrap();
    std::fs::write(root.join("file.txt"), "content").unwrap();
    let non_directory = dir.path().join("file.txt");
    std::fs::write(&non_directory, "content").unwrap();

    let entries = walk_dirs([&root, &non_directory], false, false).unwrap();

    assert_eq!(entries, [root.join("file.txt")]);
}

#[test]
fn path_to_slug_replaces_non_alphanumeric_characters() {
    let slug = path_to_slug("foo/bar baz.txt");

    assert!(slug.ends_with("foo-bar-baz-txt"));
}

#[tokio::test]
async fn treats_document_without_frontmatter_as_null_frontmatter() {
    let (_dir, file_path) = write_document("prefix---\nname: test\n---\nbody").await;

    let document = FrontmatterDocument::<Value>::read(&file_path).await.unwrap();

    assert!(document.frontmatter.is_null());
    assert_eq!(document.body, "prefix---\nname: test\n---\nbody");
}

#[tokio::test]
async fn rejects_missing_closing_delimiter() {
    let (_dir, file_path) = write_document("---\nname: test\nbody").await;

    let result = FrontmatterDocument::<Value>::read(&file_path).await;

    assert!(matches!(
        result,
        Err(DocumentError { source: headmatter::Error::Unclosed { .. }, .. })
    ));
}

#[tokio::test]
async fn rejects_invalid_yaml_frontmatter() {
    let (_dir, file_path) = write_document("---\nname: [\n---\nbody").await;

    let result = FrontmatterDocument::<Value>::read(&file_path).await;

    assert!(matches!(result, Err(DocumentError { source: headmatter::Error::Yaml(_), .. })));
}

#[tokio::test]
async fn writes_readable_frontmatter_document() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let file_path = file.path().to_owned();
    let document =
        FrontmatterDocument::new(&file_path, serde_json::json!({ "name": "test" }), "body");

    document.write().await.unwrap();
    let document = FrontmatterDocument::<Value>::read(&file_path).await.unwrap();

    assert_eq!(document.frontmatter["name"], "test");
    assert_eq!(document.body, "body");
}
