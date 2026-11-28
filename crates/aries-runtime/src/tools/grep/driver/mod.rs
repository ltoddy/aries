mod collector;
mod haystack;
mod printer;
mod search;
mod walker;

use std::path::Path;

use self::collector::Collector;
use crate::tools::grep::{GrepArgs, GrepError, GrepOutput};

pub fn run(cwd: impl AsRef<Path>, args: &GrepArgs) -> Result<GrepOutput, GrepError> {
    let collector = Collector::new(args.output_mode, args.max_results);
    walker::search_parallel(cwd.as_ref(), args, &collector)?;
    Ok(collector.finish())
}
