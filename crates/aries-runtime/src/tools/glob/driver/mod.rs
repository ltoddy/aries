mod config;
mod dir_entry;
mod filesystem;
mod patterns;
mod walk;

use std::path::{Path, PathBuf};

use crate::tools::glob::driver::config::Config;
use crate::tools::glob::driver::filesystem::is_existing_directory;
use crate::tools::glob::driver::patterns::{
    build_patterns, pattern_has_uppercase_char, patterns_match_strings_with_leading_dots,
};
use crate::tools::glob::{GlobArgs, GlobError, GlobOutput};

pub fn run(cwd: impl AsRef<Path>, args: &GlobArgs) -> Result<GlobOutput, GlobError> {
    let cwd = cwd.as_ref();
    let base_dir = resolve_base_dir(cwd, args);

    if !is_existing_directory(&base_dir) {
        return Err(GlobError::not_a_directory(base_dir));
    }

    ensure_search_pattern_is_not_a_path(args)?;

    let patterns = vec![args.pattern.clone()];
    let config = Config::new(cwd, args);

    ensure_use_hidden_option_for_leading_dot_pattern(&patterns, &config)?;

    let ignore_case = !pattern_has_uppercase_char(&args.pattern);
    let matcher = build_patterns(patterns, ignore_case)?;
    let (entries, truncated) = walk::scan(&[base_dir], matcher, &config);
    let files = entries.into_iter().map(|entry| entry.into_stripped_path(&config)).collect();

    Ok(GlobOutput::new(files, truncated))
}

fn resolve_base_dir(cwd: &Path, args: &GlobArgs) -> PathBuf {
    match &args.base_dir {
        Some(base_dir) if base_dir.is_absolute() => base_dir.clone(),
        Some(base_dir) => cwd.join(base_dir),
        None => cwd.to_path_buf(),
    }
}

fn ensure_search_pattern_is_not_a_path(args: &GlobArgs) -> Result<(), GlobError> {
    if args.full_path {
        return Ok(());
    }

    if args.pattern.contains('/') {
        return Err(GlobError::pattern_is_path(args.pattern.clone()));
    }

    Ok(())
}

fn ensure_use_hidden_option_for_leading_dot_pattern(
    patterns: &[String],
    config: &Config,
) -> Result<(), GlobError> {
    if cfg!(unix) && config.ignore_hidden && patterns_match_strings_with_leading_dots(patterns) {
        return Err(GlobError::hidden_pattern(patterns.join(", ")));
    }

    Ok(())
}
