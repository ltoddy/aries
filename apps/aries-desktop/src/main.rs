#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod acp;
mod copy;
mod error;
mod i18n;
mod ipc;
mod keymap;
mod model_form;
mod panic;
mod pet;
#[cfg(target_os = "macos")]
mod sensevoice;
mod setup;
mod startup;
mod terminal;
mod workspace;

#[cfg(target_os = "macos")]
embed_plist::embed_info_plist!("../Info.plist");

gpui_kit::actions!(
    aries_desktop,
    [
        Quit,
        Hide,
        OpenSettings,
        OpenWorkspace,
        RestoreWorkspace,
        NewSession,
        CloseTab,
        PreviousTab,
        NextTab,
        SplitTabRight,
        SplitTabDown,
        ToggleTerminal,
        NewTerminal,
        CloseTerminal,
        PreviousTerminal,
        NextTerminal,
        ToggleSidebar,
        ShowSessionsSidebar,
        ShowFilesSidebar,
        ShowGitSidebar,
    ]
);

fn main() -> std::process::ExitCode {
    error::init();
    match startup::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            error::log("无法启动 Aries Desktop", &error);
            startup::show_error(&error);
            std::process::ExitCode::FAILURE
        },
    }
}
