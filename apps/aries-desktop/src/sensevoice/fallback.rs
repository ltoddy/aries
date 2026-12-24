use std::path::PathBuf;

use gpui_kit::{App, Context, Subscription};
use tokio::runtime::Handle;

pub fn init(_: impl Into<PathBuf>, _: Handle, _: &mut App) {}

pub fn observe_installation<T: 'static>(_: &mut Context<T>) -> Option<Subscription> {
    None
}
