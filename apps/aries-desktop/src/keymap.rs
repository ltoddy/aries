use gpui_kit::component::dialog::Cancel;
use gpui_kit::component::input::{Escape, Search};
use gpui_kit::*;

use crate::i18n::settings as text;
use crate::terminal::{ClearTerminal, CopyTerminal, PasteTerminal};
use crate::workspace::files::{
    ConfirmEntry, CopyFile, CopyRelativePath, DeleteEntry, FindEntry, FindFile, NextMatch,
    PreviousFocus, PreviousMatch, RenameEntry, SaveFile,
};
use crate::workspace::settings::SendKey;
use crate::workspace::skill_editor::SaveSkill;
use crate::{
    CloseTab, NextTab, OpenWorkspace, PreviousTab, Quit, ShowFilesSidebar, ShowGitSidebar,
    ShowSessionsSidebar, SplitTabDown, SplitTabRight, ToggleSidebar,
};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod portable;

#[cfg(target_os = "macos")]
use self::macos as platform;
pub use self::platform::{
    COPY_CONTENTS_LABEL, FIND_FILE_LABEL, HAS_EXTRA_BINDINGS, SEND_WITH_MODIFIER_LABEL,
    TOGGLE_SIDEBAR_LABEL, new_session_hint,
};
#[cfg(not(target_os = "macos"))]
use self::portable as platform;

macro_rules! primary {
    ($key:literal) => {
        if platform::PRIMARY_USES_COMMAND { concat!("cmd-", $key) } else { concat!("ctrl-", $key) }
    };
}

const GIT_DIFF: &str = "GitDiff";
const DIALOG: &str = "Dialog || Dialog > (Input || TextView)";
const TERMINAL_CONTEXT: &str = "Terminal";
const FILE_VIEW_CONTEXT: &str = "FileView";
const FILE_TREE_CONTEXT: &str = "FileTree";
const FILE_TREE_CONTENT_CONTEXT: &str = "FileTreeContent";
const SKILL_EDITOR_CONTEXT: &str = "SkillEditor";

const QUIT: &str = primary!("q");
const HIDE: &str = "cmd-h";
const OPEN_SETTINGS: &str = "cmd-,";
const NEW_SESSION: &str = "cmd-n";
const TOGGLE_TERMINAL: &str = "cmd-j";
const TOGGLE_SIDEBAR: &str = primary!("b");
const OPEN_WORKSPACE: &str = primary!("alt-o");
const SHOW_SESSIONS_SIDEBAR: &str = primary!("1");
const SHOW_FILES_SIDEBAR: &str = primary!("2");
const SHOW_GIT_SIDEBAR: &str = primary!("3");
const CLOSE_TAB: &str = primary!("w");
const PREVIOUS_TAB: &str = primary!("shift-[");
const NEXT_TAB: &str = primary!("shift-]");
const PREVIOUS_TAB_ALTERNATE: &str = "ctrl-shift-tab";
const NEXT_TAB_ALTERNATE: &str = "ctrl-tab";
const SPLIT_TAB_RIGHT: &str = primary!("alt-shift-right");
const SPLIT_TAB_DOWN: &str = primary!("alt-shift-down");
const ESCAPE: &str = "escape";

const CLEAR_TERMINAL: &str = "cmd-k";
const COPY_TERMINAL: &str = "cmd-c";
const PASTE_TERMINAL: &str = "cmd-v";
const NEW_TERMINAL: &str = "cmd-t";
const CLOSE_TERMINAL: &str = "cmd-w";
const PREVIOUS_TERMINAL: &str = "cmd-shift-[";
const NEXT_TERMINAL: &str = "cmd-shift-]";

const FIND: &str = primary!("f");
const SAVE: &str = primary!("s");
const COPY: &str = primary!("shift-c");
const NEXT_MATCH: &str = primary!("g");
const PREVIOUS_MATCH: &str = primary!("shift-g");
const NEXT_MATCH_ALTERNATE: &str = "f3";
const PREVIOUS_MATCH_ALTERNATE: &str = "shift-f3";
const CONFIRM: &str = "enter";
const PREVIOUS_FOCUS: &str = "shift-tab";
const RENAME: &str = "f2";
const DELETE: &str = primary!("backspace");

pub fn init(cx: &mut App) {
    let bindings = [
        KeyBinding::new(QUIT, Quit, None),
        KeyBinding::new(OPEN_WORKSPACE, OpenWorkspace, None),
        KeyBinding::new(TOGGLE_SIDEBAR, ToggleSidebar, None),
        KeyBinding::new(SHOW_SESSIONS_SIDEBAR, ShowSessionsSidebar, None),
        KeyBinding::new(SHOW_FILES_SIDEBAR, ShowFilesSidebar, None),
        KeyBinding::new(SHOW_GIT_SIDEBAR, ShowGitSidebar, None),
        KeyBinding::new(CLOSE_TAB, CloseTab, None),
        KeyBinding::new(PREVIOUS_TAB, PreviousTab, None),
        KeyBinding::new(NEXT_TAB, NextTab, None),
        KeyBinding::new(PREVIOUS_TAB_ALTERNATE, PreviousTab, None),
        KeyBinding::new(NEXT_TAB_ALTERNATE, NextTab, None),
        KeyBinding::new(SPLIT_TAB_RIGHT, SplitTabRight, None),
        KeyBinding::new(SPLIT_TAB_DOWN, SplitTabDown, None),
        KeyBinding::new(FIND, Search, Some(GIT_DIFF)),
        KeyBinding::new(ESCAPE, Escape, Some(GIT_DIFF)),
        KeyBinding::new(ESCAPE, Cancel, Some(DIALOG)),
        KeyBinding::new(CLEAR_TERMINAL, ClearTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(COPY_TERMINAL, CopyTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(PASTE_TERMINAL, PasteTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(FIND, FindFile::new(), Some(FILE_VIEW_CONTEXT)),
        KeyBinding::new(SAVE, SaveFile::new(), Some(FILE_VIEW_CONTEXT)),
        KeyBinding::new(COPY, CopyFile::new(), Some(FILE_VIEW_CONTEXT)),
        KeyBinding::new(NEXT_MATCH, NextMatch::new(), Some(FILE_VIEW_CONTEXT)),
        KeyBinding::new(PREVIOUS_MATCH, PreviousMatch::new(), Some(FILE_VIEW_CONTEXT)),
        KeyBinding::new(NEXT_MATCH_ALTERNATE, NextMatch::new(), Some(FILE_VIEW_CONTEXT)),
        KeyBinding::new(PREVIOUS_MATCH_ALTERNATE, PreviousMatch::new(), Some(FILE_VIEW_CONTEXT)),
        KeyBinding::new(ESCAPE, Escape, Some(FILE_VIEW_CONTEXT)),
        KeyBinding::new(CONFIRM, ConfirmEntry::new(), Some(FILE_TREE_CONTENT_CONTEXT)),
        KeyBinding::new(PREVIOUS_FOCUS, PreviousFocus::new(), Some(FILE_TREE_CONTEXT)),
        KeyBinding::new(FIND, FindEntry::new(), Some(FILE_TREE_CONTEXT)),
        KeyBinding::new(ESCAPE, Escape, Some(FILE_TREE_CONTEXT)),
        KeyBinding::new(RENAME, RenameEntry::new(), Some(FILE_TREE_CONTENT_CONTEXT)),
        KeyBinding::new(DELETE, DeleteEntry::new(), Some(FILE_TREE_CONTENT_CONTEXT)),
        KeyBinding::new(COPY, CopyRelativePath::new(), Some(FILE_TREE_CONTENT_CONTEXT)),
        KeyBinding::new(SAVE, SaveSkill::new(), Some(SKILL_EDITOR_CONTEXT)),
    ];
    cx.bind_keys(bindings.into_iter().chain(platform::extra_bindings()));
}

pub fn groups(send_key: SendKey) -> Vec<(&'static str, Vec<(&'static str, String)>)> {
    let mut sessions = vec![shortcut(text::close_tab(), &[CLOSE_TAB])];
    if platform::HAS_EXTRA_BINDINGS {
        sessions.insert(0, shortcut(text::new_session(), &[NEW_SESSION]));
    }
    sessions.push(shortcut(text::next_tab(), &[NEXT_TAB, NEXT_TAB_ALTERNATE]));
    sessions.push(shortcut(text::previous_tab(), &[PREVIOUS_TAB, PREVIOUS_TAB_ALTERNATE]));
    sessions.push(shortcut(text::split_right(), &[SPLIT_TAB_RIGHT]));
    sessions.push(shortcut(text::split_down(), &[SPLIT_TAB_DOWN]));

    let mut panels = vec![
        shortcut(text::toggle_sidebar(), &[TOGGLE_SIDEBAR]),
        shortcut(text::show_sessions(), &[SHOW_SESSIONS_SIDEBAR]),
        shortcut(text::show_file_tree(), &[SHOW_FILES_SIDEBAR]),
        shortcut(text::show_git(), &[SHOW_GIT_SIDEBAR]),
    ];
    if platform::HAS_EXTRA_BINDINGS {
        panels.insert(0, shortcut(text::toggle_terminal(), &[TOGGLE_TERMINAL]));
        panels.push(shortcut(text::open_settings(), &[OPEN_SETTINGS]));
        panels.push(shortcut(text::hide_window(), &[HIDE]));
    }
    panels.push(shortcut(text::open_aries(), &[OPEN_WORKSPACE]));
    panels.push(shortcut(text::quit(), &[QUIT]));

    vec![
        (text::sessions_tabs(), sessions),
        (text::panels_windows(), panels),
        (
            text::input_dialogs(),
            vec![
                (text::send_message(), send_key.send_label().into()),
                (text::insert_newline(), send_key.newline_label().into()),
                (text::dismiss(), format_keystroke(ESCAPE)),
            ],
        ),
        (
            text::file_tree(),
            vec![
                shortcut(text::open(), &[CONFIRM]),
                shortcut(text::rename(), &[RENAME]),
                shortcut(text::delete(), &[DELETE]),
                shortcut(text::copy_relative_path(), &[COPY]),
                shortcut(text::find(), &[FIND]),
                shortcut(text::switch_focus(), &[PREVIOUS_FOCUS]),
                shortcut(text::exit_find(), &[ESCAPE]),
            ],
        ),
        (
            text::file_editor(),
            vec![
                shortcut(text::save(), &[SAVE]),
                shortcut(text::find(), &[FIND]),
                shortcut(text::next_match(), &[NEXT_MATCH, NEXT_MATCH_ALTERNATE]),
                shortcut(text::previous_match(), &[PREVIOUS_MATCH, PREVIOUS_MATCH_ALTERNATE]),
                shortcut(text::copy_file_contents(), &[COPY]),
                shortcut(text::exit_find(), &[ESCAPE]),
            ],
        ),
        (text::terminal(), terminal_shortcuts()),
        (
            text::git_diff(),
            vec![shortcut(text::find(), &[FIND]), shortcut(text::exit_find(), &[ESCAPE])],
        ),
        (text::skill_editor(), vec![shortcut(text::save(), &[SAVE])]),
    ]
}

fn terminal_shortcuts() -> Vec<(&'static str, String)> {
    let mut shortcuts = Vec::new();
    if platform::HAS_EXTRA_BINDINGS {
        shortcuts.push(shortcut(text::new_terminal(), &[NEW_TERMINAL]));
        shortcuts.push(shortcut(text::close_terminal(), &[CLOSE_TERMINAL]));
        shortcuts.push(shortcut(text::next_terminal(), &[NEXT_TERMINAL]));
        shortcuts.push(shortcut(text::previous_terminal(), &[PREVIOUS_TERMINAL]));
    }
    shortcuts.push(shortcut(text::clear_terminal(), &[CLEAR_TERMINAL]));
    shortcuts.push(shortcut(text::copy(), &[COPY_TERMINAL]));
    shortcuts.push(shortcut(text::paste(), &[PASTE_TERMINAL]));
    shortcuts
}

fn shortcut(label: &'static str, keystrokes: &[&str]) -> (&'static str, String) {
    let keys = keystrokes.iter().copied().map(format_keystroke).collect::<Vec<_>>().join(" / ");
    (label, keys)
}

fn format_keystroke(keystroke: impl AsRef<str>) -> String {
    let keystroke = keystroke.as_ref();
    keystroke.split('-').map(format_key).collect::<Vec<_>>().join(platform::KEY_SEPARATOR)
}

fn format_key(key: impl AsRef<str>) -> String {
    let key = key.as_ref();
    let label = match key {
        "cmd" => "⌘",
        "ctrl" => "Ctrl",
        "alt" => platform::ALT_LABEL,
        "shift" => platform::SHIFT_LABEL,
        "escape" => "Esc",
        "enter" => "Enter",
        "tab" => "Tab",
        "space" => "Space",
        "backspace" => platform::BACKSPACE_LABEL,
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        other => return other.to_uppercase(),
    };
    label.to_owned()
}
