use std::path::Path;

use gpui_kit::component::highlighter::Language;
use gpui_kit::component::input::{EditorState, RopeExt, TabSize};

#[derive(Debug, PartialEq, Eq)]
pub struct EditorStatus {
    pub line: u32,
    pub column: u32,
    pub selection: std::ops::Range<usize>,
    pub lines: usize,
}

impl EditorStatus {
    pub fn new(editor: &EditorState) -> Self {
        let position = editor.cursor_position();
        Self {
            line: position.line + 1,
            column: position.character + 1,
            selection: editor.selected_range(),
            lines: editor.text().lines_len(),
        }
    }
}

pub fn file_language(path: impl AsRef<Path>) -> &'static str {
    let path = path.as_ref();
    let extension =
        path.extension().and_then(|ext| ext.to_str()).unwrap_or_default().to_ascii_lowercase();
    let name = match extension.as_str() {
        "zsh" => "bash",
        "h" => "c",
        "cc" | "cxx" | "hpp" | "hh" | "hxx" => "cpp",
        "patch" => "diff",
        "htm" => "html",
        "mjs" | "cjs" | "jsx" => "javascript",
        "pyi" => "python",
        "mts" | "cts" => "typescript",
        other => other,
    };
    match Language::from_str(name) {
        Language::Plain => "plaintext",
        language => language.name(),
    }
}

#[expect(
    clippy::field_reassign_with_default,
    reason = "TabSize only exposes its Default constructor"
)]
pub fn editor_tab_size() -> TabSize {
    let mut tab = TabSize::default();
    tab.tab_size = 4;
    tab
}
