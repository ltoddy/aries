use std::io;
use std::path::PathBuf;
use std::time::Duration;

use async_channel::Sender;
use gpui_kit::component::speech::{
    AudioFormat, RecognitionSession, SpeechError, SpeechRecognizer, SpeechSink, SpeechState,
};
use gpui_kit::{App, Context, Subscription, Task, WeakEntity};
use tokio::runtime::Handle;
use transcribe_cpp::CancelToken;

use crate::i18n::session as text;

mod installation;
mod model;
mod native;

pub use self::installation::{Installation, Status};

const SAMPLE_RATE: u32 = 16_000;
const MAX_SAMPLES: usize = 30 * SAMPLE_RATE as usize;
const PREVIEW_INTERVAL_SAMPLES: usize = SAMPLE_RATE as usize;
const INFERENCE_TIMEOUT: Duration = Duration::from_secs(60);
pub const STOP_TIMEOUT: Duration = Duration::from_secs(INFERENCE_TIMEOUT.as_secs() + 10);

pub fn init(root_dir: impl Into<PathBuf>, runtime: Handle, cx: &mut App) {
    Installation::init(root_dir, runtime, cx);
}

pub fn observe_installation<T: 'static>(cx: &mut Context<T>) -> Option<Subscription> {
    Some(cx.observe_global::<Installation>(|_, cx| cx.notify()))
}

pub fn recognizer(
    state: WeakEntity<SpeechState>,
    model: impl Into<PathBuf>,
) -> impl SpeechRecognizer {
    SenseVoice::new(state, model)
}

struct SenseVoice {
    state: WeakEntity<SpeechState>,
    model: PathBuf,
}

impl SenseVoice {
    fn new(state: WeakEntity<SpeechState>, model: impl Into<PathBuf>) -> Self {
        Self { state, model: model.into() }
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
        Ok(Box::new(Session::new(self.state.clone(), self.model.as_path(), sink, cx)))
    }
}

struct Session {
    state: WeakEntity<SpeechState>,
    sink: SpeechSink,
    samples: Vec<i16>,
    last_preview: usize,
    snapshots: Sender<Vec<i16>>,
    cancel: CancelToken,
    _transcription: Task<()>,
    _quit: Subscription,
    timeout: Option<Task<()>>,
}

impl Session {
    fn new(
        state: WeakEntity<SpeechState>,
        model: impl Into<PathBuf>,
        sink: SpeechSink,
        cx: &mut App,
    ) -> Self {
        let (snapshots, audio) = async_channel::bounded(1);
        let (previews, updates) = async_channel::bounded(1);
        let cancel = CancelToken::new();
        let model = model.into();
        let worker = cx.background_executor().spawn(native::transcribe(
            model,
            audio,
            previews,
            cancel.clone(),
        ));
        let _transcription = {
            let sink = sink.clone();
            let cancel = cancel.clone();
            cx.spawn(async move |cx| {
                while let Ok(text) = updates.recv().await {
                    if cancel.is_cancelled() {
                        return;
                    }
                    cx.update(|cx| sink.hypothesis(text, cx));
                }
                let result = worker.await;
                if !cancel.is_cancelled() {
                    cx.update(|cx| match result {
                        Ok(text) => {
                            sink.phrase(text, cx);
                            sink.finish(cx);
                        },
                        Err(error) => sink.error(SpeechError::recognizer(error), cx),
                    });
                }
            })
        };
        let _quit = {
            let cancel = cancel.clone();
            cx.on_app_quit(move |_| {
                cancel.cancel();
                std::future::ready(())
            })
        };
        Self {
            state,
            sink,
            samples: Vec::new(),
            last_preview: 0,
            snapshots,
            cancel,
            _transcription,
            _quit,
            timeout: None,
        }
    }
}

impl RecognitionSession for Session {
    fn push_audio(&mut self, samples: &[i16], cx: &mut App) {
        let remaining = MAX_SAMPLES - self.samples.len();
        if self.snapshots.is_closed() || remaining == 0 {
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
        } else if self.samples.len() - self.last_preview >= PREVIEW_INTERVAL_SAMPLES {
            self.last_preview = self.samples.len();
            let _ = self.snapshots.force_send(self.samples.clone());
        }
    }

    fn finish(&mut self, cx: &mut App) {
        if self.snapshots.is_closed() {
            return;
        }
        let _ = self.snapshots.force_send(std::mem::take(&mut self.samples));
        self.snapshots.close();

        let cancel = self.cancel.clone();
        let sink = self.sink.clone();
        let deadline = cx.background_executor().timer(INFERENCE_TIMEOUT);
        self.timeout = Some(cx.spawn(async move |cx| {
            deadline.await;
            cancel.cancel();
            let error = io::Error::new(io::ErrorKind::TimedOut, text::transcription_timeout());
            cx.update(|cx| sink.error(SpeechError::recognizer(error), cx));
        }));
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}
