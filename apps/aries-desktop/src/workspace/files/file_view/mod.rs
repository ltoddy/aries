use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui_kit::component::input::EditorState;
use gpui_kit::*;
use url::Url;

mod autosave;
mod document;
mod refresh;
mod render;
mod status;
mod view;
mod watch;

use self::document::{FileDocument, ImageDocument, ReadFileError};
use self::status::EditorStatus;

const FILE_VIEW_CONTEXT: &str = "FileView";
const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
const AUTO_SAVE_DELAY: Duration = Duration::from_millis(500);
const UTF8_BOM: &[u8] = &[0xef, 0xbb, 0xbf];

actions!(file_view, [FindFile, CloseFile, CopyFile, NextMatch, PreviousMatch, SaveFile]);

impl SaveFile {
    pub fn new() -> Self {
        Self
    }
}

impl FindFile {
    pub fn new() -> Self {
        Self
    }
}

impl CloseFile {
    pub fn new() -> Self {
        Self
    }
}

impl CopyFile {
    pub fn new() -> Self {
        Self
    }
}

impl NextMatch {
    pub fn new() -> Self {
        Self
    }
}

impl PreviousMatch {
    pub fn new() -> Self {
        Self
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenFile {
    directory: PathBuf,
    path: PathBuf,
    line: Option<NonZeroUsize>,
}

impl OpenFile {
    pub fn new(directory: impl AsRef<Path>, path: impl Into<PathBuf>) -> Self {
        let directory = directory.as_ref();
        let directory = std::path::absolute(directory).unwrap_or_else(|_| directory.to_owned());
        let path: PathBuf = path.into();
        let path = if path.is_absolute() { path } else { directory.join(path) };
        Self { directory, path, line: None }
    }

    pub fn from_location(directory: impl AsRef<Path>, location: impl AsRef<str>) -> Option<Self> {
        let directory = directory.as_ref();
        let location = location.as_ref();
        let location = location.trim();
        if location.is_empty() || location.contains('\0') {
            return None;
        }
        let (location, anchor_line) = match location.rsplit_once("#L") {
            Some((path, line)) => (path, Some(line.parse::<NonZeroUsize>().ok()?)),
            None => (location, None),
        };
        let directory = std::path::absolute(directory).unwrap_or_else(|_| directory.to_owned());
        let (path, suffix_line) = match Url::parse(location) {
            Ok(url) if url.scheme() == "file" => {
                if url.query().is_some() || url.fragment().is_some() {
                    return None;
                }
                (url.to_file_path().ok()?, None)
            },
            _ => {
                let (location, suffix_line) = split_line_suffix(location)?;
                if location.is_empty() {
                    return None;
                }
                let windows_drive = location.as_bytes().get(1) == Some(&b':')
                    && location.as_bytes().first().is_some_and(u8::is_ascii_alphabetic)
                    && location.as_bytes().get(2).is_some_and(|byte| matches!(byte, b'/' | b'\\'));
                if !windows_drive
                    && (Url::parse(location).is_ok()
                        || location.contains("://")
                        || location.starts_with("//"))
                {
                    return None;
                }
                let path = if !windows_drive && location.contains('%') {
                    let base = Url::from_directory_path(&directory).ok()?;
                    let url = base.join(location).ok()?;
                    if url.scheme() != "file" || url.query().is_some() || url.fragment().is_some() {
                        return None;
                    }
                    url.to_file_path().ok()?
                } else {
                    PathBuf::from(location)
                };
                (path, suffix_line)
            },
        };
        if path.as_os_str().is_empty() || path.as_os_str().as_encoded_bytes().contains(&0) {
            return None;
        }
        let target = Self::new(directory, path);
        Some(match anchor_line.or(suffix_line) {
            Some(line) => target.with_line(line),
            None => target,
        })
    }

    pub fn with_line(mut self, line: NonZeroUsize) -> Self {
        self.line = Some(line);
        self
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn line(&self) -> Option<NonZeroUsize> {
        self.line
    }
}

fn split_line_suffix(location: &str) -> Option<(&str, Option<NonZeroUsize>)> {
    let Some((path, last)) = location.rsplit_once(':') else {
        return Some((location, None));
    };
    if last.is_empty() || !last.bytes().all(|byte| byte.is_ascii_digit()) {
        return Some((location, None));
    }
    if let Some((path, line)) = path.rsplit_once(':')
        && !line.is_empty()
        && line.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Some((path, Some(line.parse().ok()?)));
    }
    Some((path, Some(last.parse().ok()?)))
}

#[derive(Debug)]
enum FileLoadState {
    Idle,
    Loading,
    Text,
    Image,
    Failed(ReadFileError),
}

impl FileLoadState {
    fn new() -> Self {
        Self::Idle
    }

    fn loading() -> Self {
        Self::Loading
    }

    fn text() -> Self {
        Self::Text
    }

    fn image() -> Self {
        Self::Image
    }

    fn failed(error: ReadFileError) -> Self {
        Self::Failed(error)
    }

    fn is_text(&self) -> bool {
        matches!(self, Self::Text)
    }

    fn is_image(&self) -> bool {
        matches!(self, Self::Image)
    }
}

pub struct FileView {
    target: Option<OpenFile>,
    editor: Entity<EditorState>,
    state: FileLoadState,
    focus_handle: FocusHandle,
    revision: u64,
    load_task: Option<Task<()>>,
    feedback: Option<fn() -> &'static str>,
    document: Option<FileDocument>,
    image: Option<ImageDocument>,
    dirty: bool,
    saving: bool,
    save_error: Option<String>,
    status: EditorStatus,
    _subscriptions: Vec<Subscription>,
    _save_task: Option<Task<()>>,
    auto_save_task: Option<Task<()>>,
    auto_save_paused: bool,
    watch_task: Option<Task<()>>,
    watch_error: Option<String>,
    watch_identity: Option<Option<PathBuf>>,
    refresh_task: Option<Task<()>>,
    refresh_error: Option<String>,
    refresh_pending: bool,
    refresh_revision: u64,
}

impl EventEmitter<CloseFile> for FileView {}

impl Focusable for FileView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}
