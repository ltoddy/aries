use std::io;
use std::path::Path;

use transcribe_cpp::{CancelToken, Model, RunOptions};

use crate::i18n::session as text;

const SILENCE_PEAK: u16 = 32;

pub fn transcribe(model: &Path, samples: &[i16], cancel: &CancelToken) -> io::Result<String> {
    if cancel.is_cancelled() || samples.iter().all(|s| s.unsigned_abs() <= SILENCE_PEAK) {
        return Ok(String::new());
    }
    let model = Model::load(model)
        .map_err(|e| io::Error::other(text::model_load_failed(model.display(), e)))?;
    if cancel.is_cancelled() {
        return Ok(String::new());
    }
    tracing::info!(backend = %model.backend(), "SenseVoice inference backend");
    let mut session = model.session().map_err(io::Error::other)?;
    session.set_cancel_token(cancel);
    let pcm: Vec<_> = samples.iter().map(|&s| f32::from(s) / 32768.0).collect();
    let result = session.run(&pcm, &RunOptions::default());
    if cancel.is_cancelled() {
        return Ok(String::new());
    }
    let transcript = result.map_err(|e| io::Error::other(text::transcription_failed(e)))?;
    Ok(transcript.text.trim().to_owned())
}
