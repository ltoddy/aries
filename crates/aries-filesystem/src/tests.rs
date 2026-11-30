// This file contains tests generated with AI assistance.

use crate::path_to_slug;
use crate::walk::{walk_dir, walk_dirs};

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
