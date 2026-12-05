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
    CloseTab, NextTab, NextUserMessage, OpenWorkspace, PreviousTab, PreviousUserMessage, Quit,
    ShowFilesSidebar, ShowGitSidebar, ShowSessionsSidebar, SplitTabDown, SplitTabRight,
    ToggleSidebar,
};
#[cfg(target_os = "macos")]
use crate::{
    CloseTerminal, Hide, NewSession, NewTerminal, NextTerminal, OpenSettings, PreviousTerminal,
    ToggleTerminal,
};

const MACOS: bool = cfg!(target_os = "macos");

const GIT_DIFF: &str = "GitDiff";
const DIALOG: &str = "Dialog || Dialog > (Input || TextView)";
const TERMINAL_CONTEXT: &str = "Terminal";
const FILE_VIEW_CONTEXT: &str = "FileView";
const FILE_TREE_CONTEXT: &str = "FileTree";
const FILE_TREE_CONTENT_CONTEXT: &str = "FileTreeContent";
const SKILL_EDITOR_CONTEXT: &str = "SkillEditor";

const QUIT: &str = if MACOS { "cmd-q" } else { "ctrl-q" };
#[cfg(target_os = "macos")]
const QUIT_CTRL: &str = "ctrl-q";
const HIDE: &str = "cmd-h";
const OPEN_SETTINGS: &str = "cmd-,";
const NEW_SESSION: &str = "cmd-n";
const TOGGLE_TERMINAL: &str = "cmd-j";
const TOGGLE_SIDEBAR: &str = if MACOS { "cmd-b" } else { "ctrl-b" };
const OPEN_WORKSPACE: &str = if MACOS { "cmd-alt-o" } else { "ctrl-alt-o" };
const SHOW_SESSIONS_SIDEBAR: &str = if MACOS { "cmd-1" } else { "ctrl-1" };
const SHOW_FILES_SIDEBAR: &str = if MACOS { "cmd-2" } else { "ctrl-2" };
const SHOW_GIT_SIDEBAR: &str = if MACOS { "cmd-3" } else { "ctrl-3" };
const CLOSE_TAB: &str = if MACOS { "cmd-w" } else { "ctrl-w" };
const PREVIOUS_TAB: &str = if MACOS { "cmd-shift-[" } else { "ctrl-shift-[" };
const NEXT_TAB: &str = if MACOS { "cmd-shift-]" } else { "ctrl-shift-]" };
const PREVIOUS_TAB_ALTERNATE: &str = "ctrl-shift-tab";
const NEXT_TAB_ALTERNATE: &str = "ctrl-tab";
const SPLIT_TAB_RIGHT: &str = if MACOS { "cmd-alt-shift-right" } else { "ctrl-alt-shift-right" };
const SPLIT_TAB_DOWN: &str = if MACOS { "cmd-alt-shift-down" } else { "ctrl-alt-shift-down" };
const PREVIOUS_USER_MESSAGE: &str = if MACOS { "cmd-alt-up" } else { "ctrl-alt-up" };
const NEXT_USER_MESSAGE: &str = if MACOS { "cmd-alt-down" } else { "ctrl-alt-down" };
const ESCAPE: &str = "escape";

const CLEAR_TERMINAL: &str = "cmd-k";
const COPY_TERMINAL: &str = "cmd-c";
const PASTE_TERMINAL: &str = "cmd-v";
const NEW_TERMINAL: &str = "cmd-t";
const CLOSE_TERMINAL: &str = "cmd-w";
const PREVIOUS_TERMINAL: &str = "cmd-shift-[";
const NEXT_TERMINAL: &str = "cmd-shift-]";

const FIND: &str = if MACOS { "cmd-f" } else { "ctrl-f" };
const SAVE: &str = if MACOS { "cmd-s" } else { "ctrl-s" };
const COPY: &str = if MACOS { "cmd-shift-c" } else { "ctrl-shift-c" };
const NEXT_MATCH: &str = if MACOS { "cmd-g" } else { "ctrl-g" };
const PREVIOUS_MATCH: &str = if MACOS { "cmd-shift-g" } else { "ctrl-shift-g" };
const NEXT_MATCH_ALTERNATE: &str = "f3";
const PREVIOUS_MATCH_ALTERNATE: &str = "shift-f3";
const CONFIRM: &str = "enter";
const PREVIOUS_FOCUS: &str = "shift-tab";
const RENAME: &str = "f2";
const DELETE: &str = if MACOS { "cmd-backspace" } else { "ctrl-backspace" };

pub fn init(cx: &mut App) {
    let mut bindings = vec![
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
        KeyBinding::new(PREVIOUS_USER_MESSAGE, PreviousUserMessage, None),
        KeyBinding::new(NEXT_USER_MESSAGE, NextUserMessage, None),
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
    #[cfg(target_os = "macos")]
    bindings.extend([
        KeyBinding::new(QUIT_CTRL, Quit, None),
        KeyBinding::new(HIDE, Hide, None),
        KeyBinding::new(OPEN_SETTINGS, OpenSettings, None),
        KeyBinding::new(NEW_SESSION, NewSession, None),
        KeyBinding::new(TOGGLE_TERMINAL, ToggleTerminal, None),
        KeyBinding::new(NEW_TERMINAL, NewTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(CLOSE_TERMINAL, CloseTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(PREVIOUS_TERMINAL, PreviousTerminal, Some(TERMINAL_CONTEXT)),
        KeyBinding::new(NEXT_TERMINAL, NextTerminal, Some(TERMINAL_CONTEXT)),
    ]);
    cx.bind_keys(bindings);
}

pub fn groups(send_key: SendKey) -> Vec<(&'static str, Vec<(&'static str, String)>)> {
    let mut sessions = vec![shortcut(text::close_tab(), &[CLOSE_TAB])];
    if MACOS {
        sessions.insert(0, shortcut(text::new_session(), &[NEW_SESSION]));
    }
    sessions.push(shortcut(text::next_tab(), &[NEXT_TAB, NEXT_TAB_ALTERNATE]));
    sessions.push(shortcut(text::previous_tab(), &[PREVIOUS_TAB, PREVIOUS_TAB_ALTERNATE]));
    sessions.push(shortcut(text::split_right(), &[SPLIT_TAB_RIGHT]));
    sessions.push(shortcut(text::split_down(), &[SPLIT_TAB_DOWN]));
    sessions.push(shortcut(text::next_user_message(), &[NEXT_USER_MESSAGE]));
    sessions.push(shortcut(text::previous_user_message(), &[PREVIOUS_USER_MESSAGE]));

    let mut panels = vec![
        shortcut(text::toggle_sidebar(), &[TOGGLE_SIDEBAR]),
        shortcut(text::show_sessions(), &[SHOW_SESSIONS_SIDEBAR]),
        shortcut(text::show_file_tree(), &[SHOW_FILES_SIDEBAR]),
        shortcut(text::show_git(), &[SHOW_GIT_SIDEBAR]),
    ];
    if MACOS {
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
    if MACOS {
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

fn format_keystroke(keystroke: &str) -> String {
    let separator = if MACOS { " " } else { " + " };
    keystroke.split('-').map(format_key).collect::<Vec<_>>().join(separator)
}

fn format_key(key: &str) -> String {
    let label = match key {
        "cmd" => "⌘",
        "ctrl" => "Ctrl",
        "alt" if MACOS => "⌥",
        "alt" => "Alt",
        "shift" if MACOS => "⇧",
        "shift" => "Shift",
        "escape" => "Esc",
        "enter" => "Enter",
        "tab" => "Tab",
        "space" => "Space",
        "backspace" if MACOS => "⌫",
        "backspace" => "Backspace",
        "up" => "↑",
        "down" => "↓",
        "left" => "←",
        "right" => "→",
        other => return other.to_uppercase(),
    };
    label.to_owned()
}
