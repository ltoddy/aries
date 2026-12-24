use std::io;
use std::path::Path;

use async_channel::{Receiver, Sender};
use tokio::sync::Mutex;
use transcribe_cpp::{Backend, CancelToken, Model, ModelOptions, RunOptions, Session};

use crate::i18n::session as text;
use crate::sensevoice::local::SAMPLE_RATE;

static NATIVE_RUNTIME: Mutex<()> = Mutex::const_new(());
const MIN_FRAME_SAMPLES: usize = SAMPLE_RATE as usize / 40;
const SILENCE_PEAK: u16 = 32;

pub async fn transcribe(
    path: impl AsRef<Path>,
    snapshots: Receiver<Vec<i16>>,
    previews: Sender<String>,
    cancel: CancelToken,
) -> io::Result<String> {
    let path = path.as_ref();
    let mut session = None;
    let mut transcript = String::new();
    let mut decoded = 0;
    while let Ok(samples) = snapshots.recv().await {
        if cancel.is_cancelled() {
            break;
        }
        if samples.len() == decoded
            || samples.len() < MIN_FRAME_SAMPLES
            || samples.iter().all(|s| s.unsigned_abs() <= SILENCE_PEAK)
        {
            continue;
        }
        let _runtime = NATIVE_RUNTIME.lock().await;
        if cancel.is_cancelled() {
            break;
        }
        let session = match &mut session {
            Some(session) => session,
            None => session.insert(load(path, &cancel)?),
        };
        if cancel.is_cancelled() {
            break;
        }
        let pcm: Vec<_> = samples.iter().map(|&s| f32::from(s) / 32768.0).collect();
        let result = session.run(&pcm, &RunOptions::default());
        if cancel.is_cancelled() {
            break;
        }
        let next = result.map_err(|e| io::Error::other(text::transcription_failed(e)))?;
        let next = next.text.trim();
        if next != transcript {
            transcript = next.to_owned();
            if !snapshots.is_closed() {
                let _ = previews.force_send(transcript.clone());
            }
        }
        decoded = samples.len();
    }
    Ok(transcript)
}

fn load(path: impl AsRef<Path>, cancel: &CancelToken) -> io::Result<Session> {
    let path = path.as_ref();
    let mut options = ModelOptions::default();
    if !cfg!(target_os = "macos") {
        options.backend = Backend::Cpu;
    }
    let model = Model::load_with(path, &options)
        .map_err(|e| io::Error::other(text::model_load_failed(path.display(), e)))?;
    tracing::info!(backend = %model.backend(), "SenseVoice inference backend");
    let mut session = model.session().map_err(io::Error::other)?;
    session.set_cancel_token(cancel);
    Ok(session)
}
