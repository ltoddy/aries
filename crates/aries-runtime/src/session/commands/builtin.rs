#![allow(dead_code)]

use aries_communicate::{CompactionStatus, Notifier};
use nanoid::nanoid;

use crate::context::compaction::ContextCompactor;

const COMPACT: &str = "compaction";

pub const BUILTIN_COMMANDS: &[(&str, &str)] =
    &[(COMPACT, "[builtin] compress the conversation context")];

pub struct BuiltinCommandsExecutor {
    compactor: ContextCompactor,
    notifier: Notifier,
}

impl BuiltinCommandsExecutor {
    pub fn new(compactor: ContextCompactor, notifier: Notifier) -> Self {
        Self { compactor, notifier }
    }

    pub fn is_builtin_command(&self, input: impl AsRef<str>) -> bool {
        let input = input.as_ref();
        BUILTIN_COMMANDS.iter().any(|(cmd, _)| input == *cmd)
    }

    pub async fn execute(&mut self, command: impl AsRef<str>) -> bool {
        if command.as_ref() != COMPACT {
            return false;
        }
        self.compact().await;
        true
    }

    async fn compact(&mut self) {
        let compaction_id = format!("compression-{}", nanoid!());

        self.notifier.send_compaction(
            &compaction_id,
            CompactionStatus::InProgress,
            "手动触发上下文摘要压缩，开始压缩。",
        );

        match self.compactor.compact().await {
            Ok(_) => {
                self.notifier.send_compaction(
                    &compaction_id,
                    CompactionStatus::Completed,
                    "上下文摘要压缩已完成。",
                );
            },
            Err(err) => {
                self.notifier.send_compaction(
                    &compaction_id,
                    CompactionStatus::Failed,
                    err.to_string(),
                );
            },
        }
    }
}
