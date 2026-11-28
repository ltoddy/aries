use std::io;
use std::path::Path;

use grep_matcher::{LineTerminator, Matcher};
use grep_printer::{StandardBuilder, SummaryBuilder, SummaryKind};
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder};
use termcolor::{NoColor, WriteColor};

use crate::tools::grep::driver::haystack::Haystack;
use crate::tools::grep::driver::printer::Printer;
use crate::tools::grep::{BoundaryMode, CaseMode, GrepArgs, GrepError, OutputMode};

pub struct SearchWorkerBuilder {
    args: GrepArgs,
}

impl SearchWorkerBuilder {
    pub fn new(args: &GrepArgs) -> Self {
        Self { args: args.clone() }
    }

    pub fn build(&self) -> Result<SearchWorker, GrepError> {
        Ok(SearchWorker {
            matcher: build_matcher(&self.args)?,
            searcher: build_searcher(&self.args),
            printer: build_printer(&self.args),
        })
    }
}

#[derive(Clone)]
pub struct SearchWorker {
    matcher: RegexMatcher,
    searcher: Searcher,
    printer: Printer<NoColor<Vec<u8>>>,
}

impl SearchWorker {
    pub fn search(&mut self, haystack: &Haystack) -> io::Result<SearchResult> {
        search_path(&self.matcher, &mut self.searcher, &mut self.printer, haystack.path())
    }

    pub fn take_output(&mut self) -> Vec<u8> {
        std::mem::take(self.printer.get_mut().get_mut())
    }
}

pub struct SearchResult {
    has_match: bool,
}

impl SearchResult {
    pub fn has_match(&self) -> bool {
        self.has_match
    }
}

fn search_path<M: Matcher, W: WriteColor>(
    matcher: M,
    searcher: &mut Searcher,
    printer: &mut Printer<W>,
    path: &Path,
) -> io::Result<SearchResult> {
    match printer {
        Printer::Standard(printer) => {
            let mut sink = printer.sink_with_path(&matcher, path);
            searcher.search_path(&matcher, path, &mut sink)?;
            Ok(SearchResult { has_match: sink.has_match() })
        },
        Printer::Summary(printer) => {
            let mut sink = printer.sink_with_path(&matcher, path);
            searcher.search_path(&matcher, path, &mut sink)?;
            Ok(SearchResult { has_match: sink.has_match() })
        },
    }
}

pub fn build_matcher(args: &GrepArgs) -> Result<RegexMatcher, GrepError> {
    let mut builder = RegexMatcherBuilder::new();
    builder
        .multi_line(true)
        .unicode(true)
        .octal(false)
        .fixed_strings(args.fixed_strings)
        .line_terminator(Some(b'\n'))
        .dot_matches_new_line(false)
        .crlf(true);
    match args.case {
        CaseMode::Sensitive => builder.case_insensitive(false),
        CaseMode::Insensitive => builder.case_insensitive(true),
        CaseMode::Smart => builder.case_smart(true),
    };
    match args.boundary {
        Some(BoundaryMode::Line) => builder.whole_line(true),
        Some(BoundaryMode::Word) => builder.word(true),
        None => &mut builder,
    };
    builder.build(&args.pattern).map_err(|source| GrepError::regex(&args.pattern, source))
}

pub fn build_searcher(args: &GrepArgs) -> Searcher {
    let content = matches!(args.output_mode, OutputMode::Content);
    let mut builder = SearcherBuilder::new();
    builder
        .line_number(content && args.show_line_numbers)
        .max_matches(args.max_count.map(|count| count as u64))
        .line_terminator(LineTerminator::crlf())
        .binary_detection(BinaryDetection::quit(b'\x00'));
    if content {
        builder
            .before_context(args.context)
            .after_context(args.context)
            .heap_limit(Some(10 * 1024 * 1024));
    }
    builder.build()
}

fn build_printer(args: &GrepArgs) -> Printer<NoColor<Vec<u8>>> {
    match args.output_mode {
        OutputMode::Content => Printer::Standard(StandardBuilder::new().build_no_color(Vec::new())),
        OutputMode::Count => Printer::Summary(
            SummaryBuilder::new().kind(SummaryKind::Count).build_no_color(Vec::new()),
        ),
        OutputMode::FilesWithMatches => Printer::Summary(
            SummaryBuilder::new().kind(SummaryKind::PathWithMatch).build_no_color(Vec::new()),
        ),
    }
}
