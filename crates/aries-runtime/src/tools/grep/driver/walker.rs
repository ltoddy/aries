use std::path::Path;

use ignore::overrides::{Override, OverrideBuilder};
use ignore::{WalkBuilder, WalkState};
use parking_lot::Mutex;

use crate::tools::grep::driver::collector::Collector;
use crate::tools::grep::driver::haystack::HaystackBuilder;
use crate::tools::grep::driver::search::SearchWorkerBuilder;
use crate::tools::grep::{GrepArgs, GrepError, OutputMode};

pub fn search_parallel(
    cwd: impl AsRef<Path>,
    args: &GrepArgs,
    collector: &Collector,
) -> Result<(), GrepError> {
    let cwd = cwd.as_ref();
    let root = args.path.as_ref().map_or_else(|| cwd.to_owned(), |path| cwd.join(path));
    let overrides = build_overrides(&root, args)?;

    let mut haystack_builder = HaystackBuilder::new();
    haystack_builder.strip_prefix(cwd).strip_dot_prefix(true);

    let searcher = SearchWorkerBuilder::new(args).build()?;

    let mut builder = WalkBuilder::new(&root);
    builder
        .current_dir(cwd)
        .hidden(!args.hidden)
        .parents(args.respect_ignore)
        .git_ignore(args.respect_ignore)
        .git_exclude(args.respect_ignore)
        .git_global(args.respect_ignore)
        .ignore(args.respect_ignore)
        .overrides(overrides);

    let error = Mutex::new(None);
    builder.build_parallel().run(|| {
        let haystack_builder = haystack_builder.clone();
        let mut searcher = searcher.clone();
        let error = &error;
        Box::new(move |result| {
            if args.output_mode != OutputMode::FilesWithMatches && collector.truncated() {
                return WalkState::Quit;
            }
            let haystack = match haystack_builder.build_from_result(result) {
                Ok(Some(haystack)) => haystack,
                Ok(None) => return WalkState::Continue,
                Err(err) => {
                    error.lock().get_or_insert(GrepError::walk(err));
                    return WalkState::Quit;
                },
            };
            let path = haystack.path().to_owned();
            let search_result = match searcher.search(&haystack) {
                Ok(search_result) => search_result,
                Err(source) => {
                    error.lock().get_or_insert(GrepError::search(&path, source));
                    return WalkState::Quit;
                },
            };
            if !search_result.has_match() {
                return WalkState::Continue;
            }
            match args.output_mode {
                OutputMode::Content | OutputMode::Count => {
                    let output = searcher.take_output();
                    collector.push_text(&String::from_utf8_lossy(&output));
                },
                OutputMode::FilesWithMatches => {
                    searcher.take_output();
                    let Some(modified) =
                        haystack.metadata().and_then(|value| value.modified().ok())
                    else {
                        error.lock().get_or_insert(GrepError::modified(&path));
                        return WalkState::Quit;
                    };
                    collector.push_path(path, modified);
                },
            }
            WalkState::Continue
        })
    });
    error.into_inner().map_or(Ok(()), Err)
}

pub fn build_overrides(root: &Path, args: &GrepArgs) -> Result<Override, GrepError> {
    let mut builder = OverrideBuilder::new(root);
    for glob in &args.globs {
        let pattern = glob.trim_start_matches("./");
        builder.add(pattern).map_err(|source| GrepError::glob(pattern, source))?;
    }
    builder.build().map_err(|source| GrepError::glob("", source))
}
