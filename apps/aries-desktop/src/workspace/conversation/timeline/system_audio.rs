use thiserror::Error;

pub const BAND_COUNT: usize = 24;
pub type Spectrum = [f32; BAND_COUNT];

#[cfg(target_os = "macos")]
mod macos;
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

#[cfg(not(target_os = "macos"))]
#[derive(Debug)]
pub struct SystemAudio {
    _private: (),
}

#[cfg(not(target_os = "macos"))]
impl SystemAudio {
    pub fn is_supported() -> bool {
        false
    }

    pub fn start() -> Result<Self, SystemAudioError> {
        Err(SystemAudioError::unsupported())
    }

    pub fn spectrum(&mut self) -> Spectrum {
        [0.0; BAND_COUNT]
    }
}
