use std::os::unix::process::ExitStatusExt;
use std::process::ExitStatus;

use tokio::process::{Child, Command};

pub struct ProcessGroup {
    id: Option<u32>,
}

impl ProcessGroup {
    pub fn new(child: &Child) -> Self {
        Self { id: child.id() }
    }

    pub fn configure(command: &mut Command) {
        command.process_group(0);
    }

    pub fn kill(&self) {
        if let Some(group) = self.id {
            unsafe {
                libc::kill(-(group as i32), libc::SIGKILL);
            }
        }
    }
}

pub fn exit_signal(exit: &ExitStatus) -> Option<String> {
    exit.signal().map(|signal| signal.to_string())
}
