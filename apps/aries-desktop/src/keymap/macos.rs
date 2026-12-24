use gpui_kit::KeyBinding;

use crate::i18n::session as text;
use crate::keymap::{
    CLOSE_TERMINAL, HIDE, NEW_SESSION, NEW_TERMINAL, NEXT_TERMINAL, OPEN_SETTINGS,
    PREVIOUS_TERMINAL, TERMINAL_CONTEXT, TOGGLE_TERMINAL,
};
use crate::workspace::files::PreviewFile;
use crate::{
    CloseTerminal, Hide, NewSession, NewTerminal, NextTerminal, OpenSettings, PreviousTerminal,
    Quit, ToggleTerminal,
};

pub const PRIMARY_USES_COMMAND: bool = true;

pub const ALT_LABEL: &str = "⌥";
pub const BACKSPACE_LABEL: &str = "⌫";
pub const HAS_EXTRA_BINDINGS: bool = true;
pub const KEY_SEPARATOR: &str = " ";
pub const SHIFT_LABEL: &str = "⇧";
pub const TOGGLE_SIDEBAR_LABEL: &str = "⌘B";
pub const FIND_FILE_LABEL: &str = "⌘F";
pub const COPY_CONTENTS_LABEL: &str = "⌘⇧C";
pub const SEND_WITH_MODIFIER_LABEL: &str = "Command + Enter";

pub fn new_session_hint() -> String {
    text::new_session_shortcut_hint("⌘N")
}

pub fn extra_bindings() -> [KeyBinding; 10] {
    [
        KeyBinding::new("ctrl-q", Quit, None),
        KeyBinding::new(HIDE, Hide, None),
        KeyBinding::new(OPEN_SETTINGS, OpenSettings, None),
        KeyBinding::new(NEW_SESSION, NewSession, None),
        KeyBinding::new("cmd-y", PreviewFile::new(), Some("FileView && previewable")),
        KeyBinding::new(TOGGLE_TERMINAL, ToggleTerminal, None),
        KeyBinding::new(NEW_TERMINAL, NewTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(CLOSE_TERMINAL, CloseTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(PREVIOUS_TERMINAL, PreviousTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(NEXT_TERMINAL, NextTerminal, Some(TERMINAL_CONTEXT)),
    ]
}
