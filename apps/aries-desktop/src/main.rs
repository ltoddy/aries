mod acp;
mod error;
mod ipc;
mod keymap;
mod panic;
mod pet;
mod startup;
mod terminal;
mod workspace;

gpui_kit::actions!(
    aries_desktop,
    [
        Quit,
        Hide,
        OpenSettings,
        OpenWorkspace,
        NewSession,
        CloseTab,
        PreviousTab,
        NextTab,
        PreviousUserMessage,
        NextUserMessage,
        ToggleTerminal,
        ToggleSidebar,
        ShowSessionsSidebar,
        ShowFilesSidebar,
        ShowGitSidebar,
    ]
);

fn main() -> std::process::ExitCode {
    error::init();
    panic::install();
    match startup::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            error::log("无法启动 Aries Desktop", &error);
            std::process::ExitCode::FAILURE
        },
    }
}
