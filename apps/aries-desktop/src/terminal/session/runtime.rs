use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, mpsc};
use std::thread;

use alacritty_terminal::event::{Event, EventListener, WindowSize};

use crate::i18n::tools as text;
use crate::terminal::session::error::{ResizeError, StartError, WriteError};
use crate::terminal::session::worker::{Worker, run};
use crate::terminal::session::{GridSize, LockError, Screen, Status, lock, validate_dimensions};

#[derive(Clone)]
pub struct Listener {
    pub responses: Arc<Mutex<VecDeque<Vec<u8>>>>,
    pub size: Arc<Mutex<WindowSize>>,
    pub overflow: Arc<AtomicBool>,
    pub poisoned: Arc<AtomicBool>,
}

impl Listener {
    pub fn new(grid_size: GridSize) -> Self {
        Self {
            responses: Arc::new(Mutex::new(VecDeque::new())),
            size: Arc::new(Mutex::new(grid_size.window_size())),
            overflow: Arc::new(AtomicBool::new(false)),
            poisoned: Arc::new(AtomicBool::new(false)),
        }
    }
}

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        let response = match event {
            Event::PtyWrite(text) => Some(text),
            Event::ColorRequest(index, format) if index < 256 => {
                Some(format(crate::terminal::paint::indexed_rgb(index)))
            },
            Event::TextAreaSizeRequest(format) => match lock(&self.size, text::size_lock) {
                Ok(size) => Some(format(*size)),
                Err(_) => {
                    self.poisoned.store(true, Ordering::Release);
                    return;
                },
            },
            _ => None,
        };
        if let Some(response) = response {
            let Ok(mut queue) = lock(&self.responses, text::response_lock) else {
                self.poisoned.store(true, Ordering::Release);
                return;
            };
            if queue.len() < 128 && response.len() <= 65536 {
                queue.push_back(response.into_bytes());
            } else {
                self.overflow.store(true, Ordering::Release);
            }
        }
    }
}

pub struct Session {
    screen: Arc<Mutex<Screen>>,
    status: Arc<Mutex<Status>>,
    input: mpsc::SyncSender<Vec<u8>>,
    resize_requests: async_channel::Sender<GridSize>,
    cancelled: Arc<AtomicBool>,
    completion: async_channel::Receiver<()>,
}

impl Session {
    fn new(
        grid_size: GridSize,
        notifications: async_channel::Sender<()>,
        completion: async_channel::Receiver<()>,
    ) -> (Self, Worker) {
        let listener = Listener::new(grid_size);
        let screen = Arc::new(Mutex::new(Screen::new(grid_size, listener.clone())));
        let status = Arc::new(Mutex::new(Status::starting()));
        let cancelled = Arc::new(AtomicBool::new(false));
        let (input, input_receiver) = mpsc::sync_channel(128);
        let (resize_requests, resize_receiver) = async_channel::bounded(1);
        let worker = Worker::new(
            screen.clone(),
            status.clone(),
            input_receiver,
            resize_receiver,
            cancelled.clone(),
            listener,
            notifications,
        );
        (Self { screen, status, input, resize_requests, cancelled, completion }, worker)
    }

    pub fn start(
        directory: impl Into<PathBuf>,
        grid_size: GridSize,
        notifications: async_channel::Sender<()>,
    ) -> Result<Self, StartError> {
        validate_dimensions(grid_size.dimensions()).map_err(StartError::from)?;
        let (completed, completion) = async_channel::bounded(1);
        let (session, worker) = Self::new(grid_size, notifications.clone(), completion);
        let status = session.status.clone();
        let directory = directory.into();
        thread::Builder::new()
            .name("terminal-pty".into())
            .spawn(move || {
                let result = run(directory, grid_size, worker);
                if let Err(error) = result.inspect_err(|error| {
                    crate::error::log(text::worker_failed(), error);
                }) && let Ok(mut status) = lock(&status, text::status_lock)
                {
                    *status = Status::failed(error);
                }
                let _ = notifications.try_send(());
                let _ = completed.try_send(());
            })
            .map_err(StartError::worker_spawn)?;
        Ok(session)
    }

    pub async fn shutdown(self) {
        self.cancelled.store(true, Ordering::Release);
        let _ = self.completion.recv().await;
    }

    pub fn screen(&self) -> Result<MutexGuard<'_, Screen>, LockError> {
        lock(&self.screen, text::screen_lock)
    }

    pub fn status(&self) -> Status {
        lock(&self.status, text::status_lock).map_or_else(Status::failed, |status| status.clone())
    }

    pub fn write(&self, bytes: Vec<u8>) -> Result<(), WriteError> {
        if bytes.is_empty() {
            return Ok(());
        }
        if bytes.len() > 65536 {
            return Err(WriteError::too_large(bytes.len()));
        }
        if !matches!(*lock(&self.status, text::status_lock)?, Status::Starting | Status::Running) {
            return Err(WriteError::not_running());
        }
        self.input.try_send(bytes).map_err(|error| match error {
            mpsc::TrySendError::Full(_) => WriteError::queue_full(),
            mpsc::TrySendError::Disconnected(_) => WriteError::queue_closed(),
        })
    }

    pub fn resize(&self, grid_size: GridSize) -> Result<(), ResizeError> {
        validate_dimensions(grid_size.dimensions()).map_err(ResizeError::from)?;
        self.resize_requests.force_send(grid_size).map_err(|_| ResizeError::queue_closed())?;
        Ok(())
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
    }
}
