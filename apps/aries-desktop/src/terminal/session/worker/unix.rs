use std::collections::VecDeque;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use alacritty_terminal::vte::ansi::Processor;
use portable_pty::{CommandBuilder, PtySize, native_pty_system};

use crate::i18n::tools as text;
use crate::terminal::session::runtime::Listener;
use crate::terminal::session::worker::Worker;
use crate::terminal::session::{GridSize, LockError, Status, lock};

mod error;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
mod fallback;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;

use self::error::WorkerError;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
use self::fallback::{process_alive, process_ids};
#[cfg(target_os = "linux")]
use self::linux::{process_alive, process_ids};
#[cfg(target_os = "macos")]
use self::macos::{process_alive, process_ids};

pub const AVAILABLE: bool = true;

impl GridSize {
    fn pty_size(self) -> PtySize {
        let size = self.window_size();
        PtySize {
            rows: size.num_lines,
            cols: size.num_cols,
            pixel_width: size.num_cols.saturating_mul(size.cell_width),
            pixel_height: size.num_lines.saturating_mul(size.cell_height),
        }
    }
}

impl Worker {
    fn apply_pending_resize(
        &self,
        resize_pty: impl FnOnce(GridSize) -> Result<(), WorkerError>,
    ) -> Result<(), WorkerError> {
        let Ok(grid_size) = self.resize_requests.try_recv() else {
            return Ok(());
        };
        let mut screen = lock(&self.screen, text::screen_lock).map_err(WorkerError::from)?;
        if screen.grid_size() == grid_size {
            return Ok(());
        }
        let mut size = lock(&self.listener.size, text::size_lock).map_err(WorkerError::from)?;
        resize_pty(grid_size)?;
        screen.resize(grid_size);
        *size = grid_size.window_size();
        drop(size);
        drop(screen);
        let _ = self.notifications.try_send(());
        Ok(())
    }
}

pub fn run(directory: PathBuf, initial_size: GridSize, worker: Worker) -> Result<(), WorkerError> {
    let Worker { screen, status, input, cancelled, listener, notifications, .. } = &worker;
    let Listener { responses, overflow, poisoned, .. } = listener;
    if cancelled.load(Ordering::Acquire) {
        *lock(status, text::status_lock)? = Status::exited(0, None);
        return Ok(());
    }
    let directory = std::fs::canonicalize(&directory)
        .map_err(|source| WorkerError::resolve_directory(directory, source))?;
    if !directory.is_dir() {
        return Err(WorkerError::not_directory(directory));
    }
    let pair = native_pty_system()
        .openpty(initial_size.pty_size())
        .map_err(|source| WorkerError::open_pty(source.into()))?;
    let mut reader = pair
        .master
        .try_clone_reader()
        .map_err(|source| WorkerError::clone_reader(source.into()))?;
    let mut writer =
        pair.master.take_writer().map_err(|source| WorkerError::take_writer(source.into()))?;
    {
        let fd = pair.master.as_raw_fd().ok_or_else(WorkerError::missing_file_descriptor)?;
        let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
        if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
            return Err(WorkerError::nonblocking(std::io::Error::last_os_error()));
        }
    }
    let shell = shell();
    let mut command = CommandBuilder::new(&shell);
    command.arg("-l");
    command.cwd(&directory);
    command.env("TERM", "xterm-256color");
    command.env("COLORTERM", "truecolor");
    if cancelled.load(Ordering::Acquire) {
        *lock(status, text::status_lock)? = Status::exited(0, None);
        return Ok(());
    }
    let mut child = pair
        .slave
        .spawn_command(command)
        .map_err(|source| WorkerError::spawn_shell(shell, directory, source.into()))?;
    drop(pair.slave);
    let Some(pid) = child.process_id() else {
        let _ = child.kill();
        child.wait().map_err(WorkerError::wait_without_process_id)?;
        return Err(WorkerError::missing_process_id());
    };
    let mut failure = None;
    let loop_result = (|| -> Result<(), WorkerError> {
        *lock(status, text::status_lock)? = Status::running();
        let _ = notifications.try_send(());
        let mut parser: Processor = Processor::new();
        let mut buffer = [0u8; 16384];
        let mut pending = VecDeque::new();
        let mut offset = 0;
        let mut exit_seen = None;
        loop {
            if cancelled.load(Ordering::Acquire) {
                break;
            }
            if screen.is_poisoned() {
                return Err(LockError::new(text::screen_lock).into());
            }
            if status.is_poisoned() {
                return Err(LockError::new(text::status_lock).into());
            }
            if poisoned.load(Ordering::Acquire) {
                failure = Some(WorkerError::listener_lock_poisoned());
                break;
            }
            if overflow.load(Ordering::Acquire) {
                failure = Some(WorkerError::response_queue_overflow());
                break;
            }
            for _ in 0..(128 - pending.len()) {
                let Ok(bytes) = input.try_recv() else {
                    break;
                };
                pending.push_back(bytes);
            }
            worker.apply_pending_resize(|size| {
                pair.master
                    .resize(size.pty_size())
                    .map_err(|source| WorkerError::resize_pty(source.into()))
            })?;
            {
                let mut queue = lock(responses, text::response_lock)?;
                while pending.len() < 128 {
                    let Some(bytes) = queue.pop_front() else {
                        break;
                    };
                    pending.push_back(bytes);
                }
            }
            for _ in 0..128 {
                let Some(bytes) = pending.front() else {
                    break;
                };
                match writer.write(&bytes[offset..]) {
                    Ok(0) => {
                        failure = Some(WorkerError::write_zero());
                        break;
                    },
                    Ok(count) => {
                        offset += count;
                        if offset == bytes.len() {
                            pending.pop_front();
                            offset = 0;
                        }
                    },
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                        ) =>
                    {
                        break;
                    },
                    Err(error) => {
                        failure = Some(WorkerError::write_input(error));
                        break;
                    },
                }
            }
            let mut eof = false;
            for _ in 0..16 {
                match reader.read(&mut buffer) {
                    Ok(0) => {
                        eof = true;
                        break;
                    },
                    Ok(count) => {
                        let mut screen =
                            lock(screen, text::screen_lock).map_err(WorkerError::from)?;
                        parser.advance(screen.terminal_mut(), &buffer[..count]);
                        let _ = notifications.try_send(());
                    },
                    Err(error)
                        if matches!(
                            error.kind(),
                            std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                        ) =>
                    {
                        break;
                    },
                    Err(error) if error.raw_os_error() == Some(libc::EIO) => {
                        eof = true;
                        break;
                    },
                    Err(error) => {
                        failure = Some(WorkerError::read_output(error));
                        break;
                    },
                }
            }
            if failure.is_some() {
                break;
            }
            if parser
                .sync_timeout()
                .sync_timeout()
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                let mut screen = lock(screen, text::screen_lock).map_err(WorkerError::from)?;
                parser.stop_sync(screen.terminal_mut());
                let _ = notifications.try_send(());
            }
            match child_exited(pid) {
                Ok(true) => {
                    let deadline = exit_seen
                        .get_or_insert_with(|| Instant::now() + Duration::from_millis(100));
                    if eof || Instant::now() >= *deadline {
                        break;
                    }
                },
                Ok(false) => {},
                Err(error) => {
                    failure = Some(WorkerError::check_exit(error));
                    break;
                },
            }
            if eof {
                thread::sleep(Duration::from_millis(10));
            }
            thread::sleep(Duration::from_millis(5));
        }
        Ok(())
    })();
    if let Err(error) = loop_result {
        failure = Some(error);
    }
    let deadline = Instant::now() + Duration::from_millis(50);
    let session = pid as i32;
    let mut processes = session_processes(session, deadline);
    for group in [pair.master.process_group_leader(), Some(session)].into_iter().flatten() {
        if unsafe { libc::getsid(group) } == session {
            processes.push((group, group));
        }
    }
    for &(member, group) in &processes {
        signal_group(member, group, session, libc::SIGTERM);
    }
    loop {
        processes.retain(|&(member, group)| {
            (unsafe { libc::getsid(member) == session && libc::getpgid(member) == group })
                && process_alive(member)
        });
        if processes.is_empty() || Instant::now() >= deadline {
            break;
        }
        thread::sleep(
            Duration::from_millis(2).min(deadline.saturating_duration_since(Instant::now())),
        );
    }
    for &(member, group) in &processes {
        signal_group(member, group, session, libc::SIGKILL);
    }
    drop(reader);
    drop(writer);
    drop(pair.master);
    let exit = child.wait().map_err(WorkerError::wait_shell)?;
    if let Some(error) = failure {
        return Err(error);
    }
    *lock(status, text::status_lock)? =
        Status::exited(exit.exit_code(), exit.signal().map(str::to_owned));
    Ok(())
}

fn shell() -> PathBuf {
    if let Some(value) = std::env::var_os("SHELL").filter(|value| !value.is_empty()) {
        return value.into();
    }
    unsafe {
        let mut storage = vec![0u8; 16384];
        let mut record: libc::passwd = std::mem::zeroed();
        let mut entry = std::ptr::null_mut();
        let result = libc::getpwuid_r(
            libc::getuid(),
            &mut record,
            storage.as_mut_ptr().cast(),
            storage.len(),
            &mut entry,
        );
        if result == 0 && !entry.is_null() && !(*entry).pw_shell.is_null() {
            let value = std::ffi::CStr::from_ptr((*entry).pw_shell).to_string_lossy();
            if !value.is_empty() {
                return PathBuf::from(value.as_ref());
            }
        }
    }
    PathBuf::from("/bin/sh")
}

fn signal_group(pid: i32, group: i32, session: i32, signal: i32) {
    if group > 1
        && group != unsafe { libc::getpgrp() }
        && unsafe { libc::getsid(pid) } == session
        && unsafe { libc::getpgid(pid) } == group
    {
        unsafe {
            libc::kill(-group, signal);
        }
    }
}

fn session_processes(session: i32, deadline: Instant) -> Vec<(i32, i32)> {
    let pids = process_ids(session);
    let mut processes = Vec::new();
    for pid in pids {
        if Instant::now() >= deadline {
            break;
        }
        if pid > 1 && unsafe { libc::getsid(pid) } == session && process_alive(pid) {
            let group = unsafe { libc::getpgid(pid) };
            if group > 1 {
                processes.push((pid, group));
            }
        }
    }
    processes
}

fn child_exited(pid: u32) -> std::io::Result<bool> {
    let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let result = unsafe {
        libc::waitid(libc::P_PID, pid, &mut info, libc::WEXITED | libc::WNOHANG | libc::WNOWAIT)
    };
    if result < 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(unsafe { info.si_pid() } != 0)
}
