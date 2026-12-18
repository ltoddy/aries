use std::ops::Range;

use git2::{Diff, DiffLineType, FileMode, Patch};
use gpui_kit::component::diff::DiffSide;

pub const DISPLAY_CONTEXT_LINES: u32 = 1_000_000;
const MAX_INLINE_BYTES: usize = 4096;

#[derive(Clone, Debug, Default)]
struct SourceText {
    text: String,
    rows: usize,
}

impl SourceText {
    fn starts_hunk(&self, start: u32, count: u32) -> bool {
        start as usize == self.rows + usize::from(count != 0)
    }

    fn append(&mut self, number: u32, content: &str) -> Option<()> {
        if number as usize != self.rows + 1 || (self.rows > 0 && !self.text.ends_with('\n')) {
            return None;
        }
        self.text.push_str(content);
        self.rows += 1;
        Some(())
    }

    fn remove_patch_newline(&mut self) -> Option<()> {
        let text = self.text.strip_suffix('\n')?;
        if text.is_empty() || text.ends_with('\n') {
            return None;
        }
        self.text.pop();
        Some(())
    }
}

struct ChangeStart {
    rows: [usize; 2],
    bytes: [usize; 2],
}

impl ChangeStart {
    fn new(sources: &[SourceText; 2]) -> Self {
        Self {
            rows: sources.each_ref().map(|source| source.rows),
            bytes: sources.each_ref().map(|source| source.text.len()),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangeBand {
    rows: [Range<usize>; 2],
    inline: [Vec<Range<usize>>; 2],
}

impl ChangeBand {
    fn new(start: ChangeStart, sources: &[SourceText; 2]) -> Self {
        let rows = std::array::from_fn(|i| start.rows[i]..sources[i].rows);
        let mut inline: [Vec<_>; 2] = Default::default();
        let mut offsets = start.bytes;
        let old_lines = sources[0].text[offsets[0]..].split_inclusive('\n');
        let new_lines = sources[1].text[offsets[1]..].split_inclusive('\n');
        for (old, new) in old_lines.zip(new_lines) {
            if let Some(ranges) = inline_ranges(old, new) {
                for (i, range) in ranges.into_iter().enumerate() {
                    if !range.is_empty() {
                        inline[i].push(offsets[i] + range.start..offsets[i] + range.end);
                    }
                }
            }
            offsets[0] += old.len();
            offsets[1] += new.len();
        }
        Self { rows, inline }
    }

    pub fn rows(&self, side: DiffSide) -> Range<usize> {
        self.rows[side_index(side)].clone()
    }

    pub fn inline_spans(&self, side: DiffSide) -> &[Range<usize>] {
        &self.inline[side_index(side)]
    }
}

#[derive(Clone, Debug)]
pub struct ContinuousDocument {
    sources: [SourceText; 2],
    changes: Vec<ChangeBand>,
}

impl ContinuousDocument {
    pub fn from_patch(raw: &str) -> Option<Self> {
        if raw.as_bytes().contains(&0) {
            return None;
        }
        let diff = Diff::from_buffer(raw.as_bytes()).ok()?;
        if diff.deltas().len() != 1 {
            return None;
        }
        let patch = Patch::from_diff(&diff, 0).ok()??;
        let delta = patch.delta();
        if patch.num_hunks() == 0
            || delta.flags().is_binary()
            || [delta.old_file(), delta.new_file()].iter().any(|file| {
                !matches!(
                    file.mode(),
                    FileMode::Unreadable
                        | FileMode::Blob
                        | FileMode::BlobGroupWritable
                        | FileMode::BlobExecutable
                )
            })
        {
            return None;
        }
        let mut doc = Self { sources: Default::default(), changes: Vec::new() };
        for index in 0..patch.num_hunks() {
            let (hunk, count) = patch.hunk(index).ok()?;
            if !doc.sources[0].starts_hunk(hunk.old_start(), hunk.old_lines())
                || !doc.sources[1].starts_hunk(hunk.new_start(), hunk.new_lines())
            {
                return None;
            }
            let mut start = None;
            for i in 0..count {
                let line = patch.line_in_hunk(index, i).ok()?;
                match line.origin_value() {
                    DiffLineType::Context => doc.finish_band(start.take()),
                    DiffLineType::Addition | DiffLineType::Deletion => {
                        start.get_or_insert_with(|| ChangeStart::new(&doc.sources));
                    },
                    DiffLineType::AddEOFNL => {
                        doc.sources[0].remove_patch_newline()?;
                        continue;
                    },
                    DiffLineType::DeleteEOFNL => {
                        doc.sources[1].remove_patch_newline()?;
                        continue;
                    },
                    DiffLineType::ContextEOFNL => {
                        for source in &mut doc.sources {
                            source.remove_patch_newline()?;
                        }
                        continue;
                    },
                    _ => return None,
                }
                let content = std::str::from_utf8(line.content()).ok()?;
                if let Some(n) = line.old_lineno() {
                    doc.sources[0].append(n, content)?;
                }
                if let Some(n) = line.new_lineno() {
                    doc.sources[1].append(n, content)?;
                }
            }
            doc.finish_band(start);
        }
        let last = doc.changes.last()?;
        let trailing_context = doc.sources[1].rows - last.rows[1].end;
        (trailing_context < DISPLAY_CONTEXT_LINES as usize).then_some(doc)
    }

    fn finish_band(&mut self, start: Option<ChangeStart>) {
        if let Some(start) = start {
            self.changes.push(ChangeBand::new(start, &self.sources));
        }
    }

    pub fn text(&self, side: DiffSide) -> &str {
        &self.sources[side_index(side)].text
    }

    pub fn row_count(&self, side: DiffSide) -> usize {
        self.sources[side_index(side)].rows
    }

    pub fn changes(&self) -> &[ChangeBand] {
        &self.changes
    }

    pub fn opposite_row(&self, side: DiffSide, row: f64) -> f64 {
        let from = side_index(side);
        let to = 1 - from;
        let from_rows = self.sources[from].rows as f64;
        let to_rows = self.sources[to].rows as f64;
        if from_rows == 0. || to_rows == 0. {
            return 0.;
        }
        let row = row.max(0.).min(from_rows);
        let index = self.changes.partition_point(|band| band.rows[from].end as f64 <= row);
        let Some(band) = self.changes.get(index) else { return to_rows - (from_rows - row) };
        let src = &band.rows[from];
        let dst = &band.rows[to];
        let offset = row - src.start as f64;
        if offset < 0. {
            dst.start as f64 + offset
        } else {
            dst.start as f64 + offset * dst.len() as f64 / src.len() as f64
        }
    }

    pub fn context_folds(&self, side: DiffSide, context: usize) -> Vec<Range<usize>> {
        let side = side_index(side);
        let rows = self.sources[side].rows;
        let mut visible_end = 0;
        let mut folds = Vec::new();
        for band in &self.changes {
            let changed = &band.rows[side];
            let end = changed.start.saturating_sub(context);
            if visible_end < end {
                folds.push(visible_end..end);
            }
            visible_end = changed.end.saturating_add(context).min(rows);
        }
        if visible_end < rows {
            folds.push(visible_end..rows);
        }
        folds
    }
}

fn side_index(side: DiffSide) -> usize {
    match side {
        DiffSide::Original => 0,
        DiffSide::Modified => 1,
    }
}

fn inline_ranges(old: &str, new: &str) -> Option<[Range<usize>; 2]> {
    fn without_ending(line: &str) -> &str {
        line.strip_suffix("\r\n").or_else(|| line.strip_suffix('\n')).unwrap_or(line)
    }
    fn common_bytes(a: impl Iterator<Item = char>, b: impl Iterator<Item = char>) -> usize {
        a.zip(b).take_while(|(a, b)| a == b).map(|(c, _)| c.len_utf8()).sum()
    }
    let old = without_ending(old);
    let new = without_ending(new);
    if old.len().max(new.len()) > MAX_INLINE_BYTES {
        return None;
    }
    let prefix = common_bytes(old.chars(), new.chars());
    let suffix = common_bytes(old[prefix..].chars().rev(), new[prefix..].chars().rev());
    Some([prefix..old.len() - suffix, prefix..new.len() - suffix])
}
