use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, mpsc};

use crate::terminal::session::runtime::Listener;
use crate::terminal::session::{GridSize, Screen, Status};

#[cfg(unix)]
mod unix;
#[cfg(not(unix))]
mod unsupported;

#[cfg(unix)]
pub use self::unix::{AVAILABLE, run};
#[cfg(not(unix))]
pub use self::unsupported::{AVAILABLE, run};

#[cfg_attr(not(unix), allow(dead_code))]
pub struct Worker {
    screen: Arc<Mutex<Screen>>,
    status: Arc<Mutex<Status>>,
    input: mpsc::Receiver<Vec<u8>>,
    resize_requests: async_channel::Receiver<GridSize>,
    cancelled: Arc<AtomicBool>,
    listener: Listener,
    notifications: async_channel::Sender<()>,
}

impl Worker {
    pub fn new(
        screen: Arc<Mutex<Screen>>,
        status: Arc<Mutex<Status>>,
        input: mpsc::Receiver<Vec<u8>>,
        resize_requests: async_channel::Receiver<GridSize>,
        cancelled: Arc<AtomicBool>,
        listener: Listener,
        notifications: async_channel::Sender<()>,
    ) -> Self {
        Self { screen, status, input, resize_requests, cancelled, listener, notifications }
    }
}
