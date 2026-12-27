use std::path::{Path, PathBuf};
use std::str::Utf8Error;
use std::sync::Arc;
use std::time::Duration;
use std::{fs, io};

use gpui_kit::SharedString;
use thiserror::Error;

pub use self::read::{ImageDocument, read_file, read_file_with_identity};
pub use self::save::save_document;
use crate::i18n::tools as text;
use crate::workspace::files::file_view::UTF8_BOM;
use crate::workspace::files::fs::{open_for_read, same_file_identity};

mod read;
mod save;

#[derive(Debug, Error)]
pub enum ReadFileError {
    #[error("{}", text::file_read_failed(.0))]
    Io(#[source] io::Error),
    #[error("{}", text::file_not_regular())]
    NotRegular,
    #[error("{}", text::file_too_large())]
    TooLarge,
    #[error("{}", text::binary_file())]
    Binary,
    #[error("{}", text::invalid_utf8(.0))]
    InvalidUtf8(#[source] Utf8Error),
}

impl ReadFileError {
    fn io(error: io::Error) -> Self {
        Self::Io(error)
    }

    fn not_regular() -> Self {
        Self::NotRegular
    }

    fn too_large() -> Self {
        Self::TooLarge
    }

    fn binary() -> Self {
        Self::Binary
    }

    fn invalid_utf8(error: Utf8Error) -> Self {
        Self::InvalidUtf8(error)
    }

    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Io(_))
    }

    pub fn can_open_externally(&self) -> bool {
        !matches!(self, Self::Io(_) | Self::NotRegular)
    }
}

fn open_regular_file(path: impl AsRef<Path>) -> Result<fs::File, ReadFileError> {
    let path = path.as_ref();
    let metadata = fs::metadata(path).map_err(ReadFileError::io)?;
    if !metadata.is_file() {
        return Err(ReadFileError::not_regular());
    }
    let file = open_for_read(path).map_err(ReadFileError::io)?;
    if !file.metadata().map_err(ReadFileError::io)?.is_file() {
        return Err(ReadFileError::not_regular());
    }
    Ok(file)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineEnding {
    Lf,
    CrLf,
    Cr,
}

impl LineEnding {
    fn lf() -> Self {
        Self::Lf
    }

    fn crlf() -> Self {
        Self::CrLf
    }

    fn cr() -> Self {
        Self::Cr
    }

    fn text(self) -> &'static str {
        match self {
            Self::Lf => "\n",
            Self::CrLf => "\r\n",
            Self::Cr => "\r",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Lf => "LF",
            Self::CrLf => "CRLF",
            Self::Cr => "CR",
        }
    }
}

#[derive(Clone, Debug)]
pub struct FileDocument {
    metadata: fs::Metadata,
    original: Arc<[u8]>,
    pub content: SharedString,
    pub bom: bool,
    endings: Vec<LineEnding>,
    line_ending: LineEnding,
}

impl FileDocument {
    fn new(location: impl AsRef<Path>, original: Vec<u8>) -> Result<Self, ReadFileError> {
        let location = location.as_ref();
        let metadata = fs::metadata(location).map_err(ReadFileError::io)?;
        let bom = original.starts_with(UTF8_BOM);
        Self::new_with_bom(metadata, original, bom)
    }

    fn new_with_bom(
        metadata: fs::Metadata,
        original: Vec<u8>,
        bom: bool,
    ) -> Result<Self, ReadFileError> {
        let bytes =
            if bom { original.strip_prefix(UTF8_BOM).unwrap_or(&original) } else { &original };
        if bytes.iter().any(|byte| matches!(byte, 0..=8 | 11 | 14..=31 | 127)) {
            return Err(ReadFileError::binary());
        }
        let text = std::str::from_utf8(bytes).map_err(ReadFileError::invalid_utf8)?;
        let mut content = String::with_capacity(text.len());
        let mut endings = Vec::new();
        let mut chars = text.chars().peekable();
        while let Some(ch) = chars.next() {
            match ch {
                '\r' => {
                    let ending = if chars.peek() == Some(&'\n') {
                        chars.next();
                        LineEnding::crlf()
                    } else {
                        LineEnding::cr()
                    };
                    endings.push(ending);
                    content.push('\n');
                },
                '\n' => {
                    endings.push(LineEnding::lf());
                    content.push('\n');
                },
                _ => content.push(ch),
            }
        }
        let line_ending = endings.first().copied().unwrap_or_else(LineEnding::lf);
        Ok(Self {
            metadata,
            original: original.into(),
            content: content.into(),
            bom,
            endings,
            line_ending,
        })
    }

    fn encode(&self, content: impl AsRef<str>) -> Vec<u8> {
        let content = content.as_ref();
        let mut bytes = Vec::with_capacity(content.len() + self.endings.len() + UTF8_BOM.len());
        if self.bom {
            bytes.extend_from_slice(UTF8_BOM);
        }
        let content = content.replace("\r\n", "\n").replace('\r', "\n");
        let mut endings =
            vec![self.line_ending; content.bytes().filter(|byte| *byte == b'\n').count()];
        if self.endings.iter().any(|ending| *ending != self.line_ending) {
            let original = self.content.replace("\r\n", "\n").replace('\r', "\n");
            let diff = similar::TextDiff::configure()
                .timeout(Duration::from_millis(200))
                .diff_lines(&original, &content);
            for op in diff.ops() {
                for (old, new) in op.old_range().zip(op.new_range()) {
                    if let Some(ending) = self.endings.get(old)
                        && let Some(destination) = endings.get_mut(new)
                    {
                        *destination = *ending;
                    }
                }
            }
        }
        for (ix, line) in content.split_inclusive('\n').enumerate() {
            if let Some(line) = line.strip_suffix('\n') {
                bytes.extend_from_slice(line.as_bytes());
                bytes.extend_from_slice(endings[ix].text().as_bytes());
            } else {
                bytes.extend_from_slice(line.as_bytes());
            }
        }
        bytes
    }

    pub fn preserve_draft_on_refresh(
        &self,
        draft: impl AsRef<str>,
        disk: &Result<FileContent, ReadFileError>,
        save_error: &mut Option<String>,
    ) -> bool {
        let draft = draft.as_ref();
        if draft == self.content.as_ref() {
            return false;
        }
        let conflict = match disk {
            Ok(FileContent::Text(document))
                if self.original == document.original
                    && same_file_identity(&self.metadata, &document.metadata) =>
            {
                return true;
            },
            Ok(_) => SaveFileError::conflict().to_string(),
            Err(error) => format!("{} {error}", SaveFileError::conflict()),
        };
        *save_error = Some(conflict);
        true
    }

    pub fn ending_label(&self) -> &'static str {
        if self.endings.iter().any(|ending| *ending != self.line_ending) {
            text::mixed_endings()
        } else {
            self.line_ending.label()
        }
    }
}

pub enum FileContent {
    Text(FileDocument),
    Image(ImageDocument),
}

impl FileContent {
    fn text(document: FileDocument) -> Self {
        Self::Text(document)
    }

    fn image(document: ImageDocument) -> Self {
        Self::Image(document)
    }
}

#[derive(Debug, Error)]
pub enum SaveFileError {
    #[error("{}", text::save_failed(path.display(), source))]
    Io { path: PathBuf, source: io::Error },
    #[error("{}", text::save_conflict())]
    Conflict,
    #[error("{}", text::save_readonly())]
    Readonly,
    #[error("{}", text::save_check_failed(.0))]
    Read(#[source] ReadFileError),
}

impl SaveFileError {
    pub fn should_refresh(&self) -> bool {
        matches!(
            self,
            Self::Conflict | Self::Read(ReadFileError::Io(_) | ReadFileError::NotRegular)
        ) || matches!(self, Self::Io { source, .. } if source.kind() == io::ErrorKind::NotFound)
    }

    fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io { path: path.into(), source }
    }

    fn conflict() -> Self {
        Self::Conflict
    }

    fn readonly() -> Self {
        Self::Readonly
    }

    fn read(error: ReadFileError) -> Self {
        Self::Read(error)
    }
}
