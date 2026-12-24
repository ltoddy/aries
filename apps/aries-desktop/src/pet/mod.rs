mod activity;
mod error;
#[cfg(not(target_os = "linux"))]
mod fallback;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(target_os = "macos"))]
mod portable;
mod position;
mod sprites;
mod status_card;
mod view;

pub use self::activity::{PetActivity, PetSession};
pub use self::error::PetError;
#[cfg(not(target_os = "linux"))]
use self::fallback::Surface;
#[cfg(target_os = "linux")]
use self::linux::{Surface, open_pet_window};
#[cfg(target_os = "macos")]
use self::macos::{configure, configure_on_create};
#[cfg(target_os = "macos")]
pub use self::macos::{show_main, try_hide_main};
#[cfg(not(target_os = "macos"))]
use self::portable::{configure, configure_on_create};
#[cfg(not(target_os = "macos"))]
pub use self::portable::{show_main, try_hide_main};
#[cfg(not(target_os = "linux"))]
use self::view::open_popup as open_pet_window;
pub use self::view::{init, open_workspace, set_visible};
