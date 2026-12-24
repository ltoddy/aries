use crate::workspace::conversation::timeline::system_audio::{
    BAND_COUNT, Spectrum, SystemAudioError,
};

#[derive(Debug)]
pub struct SystemAudio {
    _private: (),
}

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
