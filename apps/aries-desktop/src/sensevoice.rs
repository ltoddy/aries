#[cfg(not(target_os = "macos"))]
mod fallback;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(not(target_os = "macos"))]
pub use self::fallback::{init, observe_installation};
#[cfg(target_os = "macos")]
pub use self::macos::{Installation, STOP_TIMEOUT, Status, init, observe_installation, recognizer};
