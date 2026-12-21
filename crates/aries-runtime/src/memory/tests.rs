use super::*;

#[test]
fn normalized_path_replaces_non_alphanumeric_characters() {
    let slug = normalized_path("foo/bar baz.txt");

    assert!(slug.ends_with("foo-bar-baz-txt"));
}
