pub mod installation;
mod model;
mod native;

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::speech::{
    AudioFormat, RecognitionSession, SpeechError, SpeechRecognizer, SpeechSink, SpeechState,
};
use gpui_kit::{App, Task, WeakEntity};
use tokio::sync::Mutex;
use transcribe_cpp::CancelToken;

use crate::i18n::session as text;

static NATIVE_RUNTIME: Mutex<()> = Mutex::const_new(());

const SAMPLE_RATE: u32 = 16_000;
const MAX_SAMPLES: usize = 30 * SAMPLE_RATE as usize;
const INFERENCE_TIMEOUT: Duration = Duration::from_secs(60);
pub const STOP_TIMEOUT: Duration = Duration::from_secs(INFERENCE_TIMEOUT.as_secs() + 10);

pub fn recognizer(state: WeakEntity<SpeechState>, model: PathBuf) -> impl SpeechRecognizer {
    SenseVoice::new(state, model)
}

struct SenseVoice {
    state: WeakEntity<SpeechState>,
    model: PathBuf,
}

impl SenseVoice {
    fn new(state: WeakEntity<SpeechState>, model: PathBuf) -> Self {
        Self { state, model }
    }
}

impl SpeechRecognizer for SenseVoice {
    fn audio_format(&self) -> AudioFormat {
        AudioFormat::new(SAMPLE_RATE, 1)
    }

    fn start(
        &self,
        sink: SpeechSink,
        cx: &mut App,
    ) -> Result<Box<dyn RecognitionSession>, SpeechError> {
        if !self.model.is_file() {
            return Err(SpeechError::recognizer(io::Error::new(
                io::ErrorKind::NotFound,
                text::missing_model(self.model.display()),
            )));
        }
        sink.ready(cx);
        Ok(Box::new(Session::new(self.state.clone(), self.model.clone(), sink)))
    }
}

struct Session {
    state: WeakEntity<SpeechState>,
    model: Option<PathBuf>,
    sink: SpeechSink,
    samples: Vec<i16>,
    cancel: CancelToken,
    transcription: Option<Task<()>>,
}

impl Session {
    fn new(state: WeakEntity<SpeechState>, model: PathBuf, sink: SpeechSink) -> Self {
        Self {
            state,
            model: Some(model),
            sink,
            samples: Vec::new(),
            cancel: CancelToken::new(),
            transcription: None,
        }
    }
}

impl RecognitionSession for Session {
    fn push_audio(&mut self, samples: &[i16], cx: &mut App) {
        let remaining = MAX_SAMPLES - self.samples.len();
        if self.model.is_none() || remaining == 0 {
            return;
        }
        self.samples.extend_from_slice(&samples[..samples.len().min(remaining)]);
        if self.samples.len() == MAX_SAMPLES {
            let state = self.state.clone();
            let cancel = self.cancel.clone();
            cx.defer(move |cx| {
                if !cancel.is_cancelled() {
                    let _ = state.update(cx, SpeechState::stop);
                }
            });
        }
    }

    fn finish(&mut self, cx: &mut App) {
        let Some(model) = self.model.take() else { return };
        let samples = std::mem::take(&mut self.samples);
        if samples.is_empty() {
            self.sink.finish(cx);
            return;
        }

        let cancel = self.cancel.clone();
        let worker = cx.background_executor().spawn(async move {
            let _runtime = NATIVE_RUNTIME.lock().await;
            native::transcribe(&model, &samples, &cancel)
        });
        let cancel = self.cancel.clone();
        let quit = cx.on_app_quit(move |_| {
            cancel.cancel();
            std::future::ready(())
        });
        let cancel = self.cancel.clone();
        let sink = self.sink.clone();
        let deadline = cx.background_executor().timer(INFERENCE_TIMEOUT);
        self.transcription = Some(cx.spawn(async move |cx| {
            let result = tokio::select! {
                result = worker => result,
                _ = deadline => Err(io::Error::new(io::ErrorKind::TimedOut, text::transcription_timeout())),
            };
            drop(quit);
            if cancel.is_cancelled() {
                return;
            }
            cx.update(|cx| match result {
                Ok(text) => {
                    if !text.is_empty() {
                        sink.phrase(text, cx);
                    }
                    sink.finish(cx);
                },
                Err(error) => {
                    cancel.cancel();
                    sink.error(SpeechError::recognizer(error), cx);
                },
            });
        }));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
