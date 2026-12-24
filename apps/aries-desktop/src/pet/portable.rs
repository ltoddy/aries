use gpui_kit::{App, Window};

use crate::pet::PetError;

pub fn configure_on_create(_: &mut Window) {}

pub fn configure(_: &mut Window) -> Result<(), PetError> {
    Ok(())
}

pub fn try_hide_main(_: &mut Window, _: &App) -> bool {
    false
}

pub fn show_main(window: &mut Window) {
    window.activate_window();
}
