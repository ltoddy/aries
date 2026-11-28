use std::ffi::OsStr;

use globset::{Glob, GlobBuilder, GlobMatcher, GlobSet, GlobSetBuilder};

use crate::tools::glob::GlobError;

pub trait Matcher {
    fn matches_path(&self, path: &OsStr) -> bool;
}

pub type Patterns = Box<dyn Matcher + Send + Sync>;

impl Matcher for GlobSet {
    fn matches_path(&self, path: &OsStr) -> bool {
        self.matches_all(path)
    }
}

impl Matcher for GlobMatcher {
    fn matches_path(&self, path: &OsStr) -> bool {
        self.is_match(path)
    }
}

pub struct MatchAll;

impl Matcher for MatchAll {
    fn matches_path(&self, _path: &OsStr) -> bool {
        true
    }
}

pub fn build_patterns(patterns: Vec<String>, ignore_case: bool) -> Result<Patterns, GlobError> {
    if patterns.is_empty() || is_empty_pattern(&patterns) {
        return Ok(Box::new(MatchAll));
    }

    build_glob_matcher(patterns, ignore_case)
}

pub fn pattern_has_uppercase_char(pattern: &str) -> bool {
    pattern.chars().any(char::is_uppercase)
}

pub fn patterns_match_strings_with_leading_dots(patterns: &[String]) -> bool {
    patterns.iter().any(|pattern| pattern.starts_with('.'))
}

fn build_glob_matcher(patterns: Vec<String>, ignore_case: bool) -> Result<Patterns, GlobError> {
    if let [pattern] = patterns.as_slice() {
        let glob = build_glob(pattern, ignore_case)
            .map_err(|source| GlobError::pattern(pattern.clone(), source))?;

        return Ok(Box::new(glob.compile_matcher()));
    }

    let mut builder = GlobSetBuilder::new();
    for pattern in &patterns {
        let glob = build_glob(pattern, ignore_case)
            .map_err(|source| GlobError::pattern(pattern.clone(), source))?;
        builder.add(glob);
    }

    builder
        .build()
        .map(|set| Box::new(set) as Patterns)
        .map_err(|source| GlobError::glob_set(patterns.join(", "), source))
}

fn build_glob(pattern: &str, ignore_case: bool) -> Result<Glob, globset::Error> {
    GlobBuilder::new(pattern).literal_separator(true).case_insensitive(ignore_case).build()
}

fn is_empty_pattern(patterns: &[String]) -> bool {
    patterns.len() == 1 && patterns[0].is_empty()
}
