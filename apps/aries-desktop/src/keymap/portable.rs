use gpui_kit::KeyBinding;

use crate::i18n::session as text;

pub const PRIMARY_USES_COMMAND: bool = false;

pub const ALT_LABEL: &str = "Alt";
pub const BACKSPACE_LABEL: &str = "Backspace";
pub const HAS_EXTRA_BINDINGS: bool = false;
pub const KEY_SEPARATOR: &str = " + ";
pub const SHIFT_LABEL: &str = "Shift";
pub const TOGGLE_SIDEBAR_LABEL: &str = "Ctrl+B";
pub const FIND_FILE_LABEL: &str = "Ctrl+F";
pub const COPY_CONTENTS_LABEL: &str = "Ctrl+Shift+C";
pub const SEND_WITH_MODIFIER_LABEL: &str = "Ctrl + Enter";

pub fn new_session_hint() -> String {
    text::new_session_hint().to_owned()
}

pub fn extra_bindings() -> [KeyBinding; 0] {
    []
}
