#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub use linux::{build_release, bundle, desktop_entry};
#[cfg(target_os = "macos")]
pub use macos::{APP_NAME, assemble_app_bundle, bundle};
#[cfg(target_os = "windows")]
pub use windows::{build_release, bundle};
