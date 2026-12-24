#[cfg(not(target_os = "macos"))]
mod fallback;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(not(target_os = "macos"))]
pub use self::fallback::button;
#[cfg(target_os = "macos")]
pub use self::macos::button;
