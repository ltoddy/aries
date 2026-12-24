use gpui_kit::{App, Menu, MenuItem, WindowBackgroundAppearance};

use crate::i18n::app as text;
use crate::{
    Hide, OpenSettings, Quit, RestoreWorkspace, ShowFilesSidebar, ShowGitSidebar,
    ShowSessionsSidebar,
};

embed_plist::embed_info_plist!("../../Info.plist");

pub const WINDOW_BACKGROUND: WindowBackgroundAppearance = WindowBackgroundAppearance::Blurred;
pub const TITLEBAR_INSET: f32 = 80.;

pub fn install_actions(cx: &mut App) {
    cx.on_action(|_: &Hide, cx| cx.hide());
    install_menu(cx);
}

pub fn install_menu(cx: &mut App) {
    cx.set_menus([Menu::new("Aries Desktop").items([
        MenuItem::action(text::show_workspace(), RestoreWorkspace),
        MenuItem::action(text::settings(), OpenSettings),
        MenuItem::action(text::show_sessions(), ShowSessionsSidebar),
        MenuItem::action(text::show_files(), ShowFilesSidebar),
        MenuItem::action(text::show_git(), ShowGitSidebar),
        MenuItem::separator(),
        MenuItem::action(text::hide_app(), Hide),
        MenuItem::separator(),
        MenuItem::action(text::quit_app(), Quit),
    ])]);
}
