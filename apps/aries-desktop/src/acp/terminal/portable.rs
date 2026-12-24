use std::process::ExitStatus;

use tokio::process::{Child, Command};

pub struct ProcessGroup;

impl ProcessGroup {
    pub fn new(_: &Child) -> Self {
        Self
    }

    pub fn configure(_: &mut Command) {}

    pub fn kill(&self) {}
}

pub fn exit_signal(_: &ExitStatus) -> Option<String> {
    None
}
