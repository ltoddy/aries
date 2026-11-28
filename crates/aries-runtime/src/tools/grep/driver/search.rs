use std::io;

use grep_matcher::LineTerminator;
use grep_printer::{StandardBuilder, SummaryBuilder, SummaryKind};
use grep_regex::{RegexMatcher, RegexMatcherBuilder};
use grep_searcher::{BinaryDetection, Searcher, SearcherBuilder};

use crate::tools::grep::driver::haystack::Haystack;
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
            args: self.args.clone(),
            matcher: build_matcher(&self.args)?,
            searcher: build_searcher(&self.args),
        })
    }
}

#[derive(Clone)]
pub struct SearchWorker {
    args: GrepArgs,
    matcher: RegexMatcher,
    searcher: Searcher,
}

impl SearchWorker {
    pub fn search(&mut self, haystack: &Haystack) -> io::Result<SearchResult> {
        let path = haystack.path();
        match self.args.output_mode {
            OutputMode::Content => {
                let mut printer = StandardBuilder::new().build_no_color(Vec::new());
                let has_match = {
                    let mut sink = printer.sink_with_path(&self.matcher, path);
                    self.searcher.search_path(&self.matcher, path, &mut sink)?;
                    sink.has_match()
                };
                let output = printer.into_inner().into_inner();
                Ok(SearchResult::new(has_match, output))
            },
            OutputMode::Count => {
                let mut printer =
                    SummaryBuilder::new().kind(SummaryKind::Count).build_no_color(Vec::new());
                let has_match = {
                    let mut sink = printer.sink_with_path(&self.matcher, path);
                    self.searcher.search_path(&self.matcher, path, &mut sink)?;
                    sink.has_match()
                };
                let output = printer.into_inner().into_inner();
                Ok(SearchResult::new(has_match, output))
            },
            OutputMode::FilesWithMatches => {
                let mut printer = SummaryBuilder::new()
                    .kind(SummaryKind::PathWithMatch)
                    .build_no_color(Vec::new());
                let has_match = {
                    let mut sink = printer.sink_with_path(&self.matcher, path);
                    self.searcher.search_path(&self.matcher, path, &mut sink)?;
                    sink.has_match()
                };
                Ok(SearchResult::new(has_match, Vec::new()))
            },
        }
    }
}

pub struct SearchResult {
    has_match: bool,
    output: Vec<u8>,
}

impl SearchResult {
    fn new(has_match: bool, output: Vec<u8>) -> Self {
        Self { has_match, output }
    }

    pub fn has_match(&self) -> bool {
        self.has_match
    }

    pub fn output(&self) -> &[u8] {
        &self.output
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
