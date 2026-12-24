use thiserror::Error;

pub const BAND_COUNT: usize = 24;
pub type Spectrum = [f32; BAND_COUNT];

#[cfg(not(target_os = "macos"))]
mod fallback;
#[cfg(target_os = "macos")]
mod macos;

#[cfg(not(target_os = "macos"))]
pub use self::fallback::SystemAudio;
#[cfg(target_os = "macos")]
pub use self::macos::SystemAudio;

#[derive(Debug, Error)]
pub enum SystemAudioError {
    #[error("system playback metering requires Core Audio process taps on macOS 14.2 or later")]
    Unsupported,
    #[cfg(target_os = "macos")]
    #[error("could not start the system playback meter (Core Audio status {0})")]
    Start(i32),
}

impl SystemAudioError {
    fn unsupported() -> Self {
        Self::Unsupported
    }

    #[cfg(target_os = "macos")]
    fn start(status: i32) -> Self {
        Self::Start(status)
    }
}
