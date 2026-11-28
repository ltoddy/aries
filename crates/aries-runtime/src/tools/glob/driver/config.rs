use std::path::{Path, PathBuf};
use std::thread::available_parallelism;

use crate::tools::glob::GlobArgs;

pub struct Config {
    pub cwd: PathBuf,

    pub full_path_base: Option<PathBuf>,

    pub ignore_hidden: bool,

    pub read_fdignore: bool,

    pub read_parent_ignore: bool,

    pub read_vcsignore: bool,

    pub max_results: Option<usize>,

    pub threads: usize,
}

impl Config {
    pub fn new(cwd: &Path, args: &GlobArgs) -> Self {
        Self {
            cwd: cwd.to_path_buf(),
            full_path_base: args.full_path.then(|| cwd.to_path_buf()),
            ignore_hidden: !args.hidden,
            read_fdignore: args.respect_ignore,
            read_parent_ignore: args.respect_ignore,
            read_vcsignore: args.respect_ignore,
            max_results: Some(args.limit).filter(|limit| *limit > 0),
            threads: available_parallelism().map_or(1, |threads| threads.get()),
        }
    }
}
