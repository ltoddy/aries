use std::ops::Range;

use agent_client_protocol::v1::schema::{CompactionStatus, ToolCallStatus};

use crate::workspace::conversation::model::{Conversation, Message, Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Plain,
    Summary(usize),
    Work(usize),
}

#[derive(Clone, Debug)]
pub struct TurnSpan {
    start: usize,
    end: usize,
    outcome: WorkOutcome,
}

impl TurnSpan {
    fn new(start: usize, end: usize, outcome: WorkOutcome) -> Self {
        Self { start, end, outcome }
    }

    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    pub fn outcome(&self) -> WorkOutcome {
        self.outcome
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorkOutcome {
    tool_successes: usize,
    tool_failures: usize,
    interrupted_tools: usize,
    compaction_failures: usize,
}

impl WorkOutcome {
    fn from_messages(messages: &[Message]) -> Self {
        let mut outcome = Self::default();
        for message in messages {
            if let Some(tool) = message.tool_call() {
                if tool.is_interrupted() {
                    outcome.interrupted_tools += 1;
                } else {
                    match tool.call().status {
                        ToolCallStatus::Completed => outcome.tool_successes += 1,
                        ToolCallStatus::Failed => outcome.tool_failures += 1,
                        _ => {},
                    }
                }
            } else if message
                .compaction()
                .is_some_and(|state| state.status == CompactionStatus::Failed)
            {
                outcome.compaction_failures += 1;
            }
        }
        outcome
    }

    pub fn tool_successes(self) -> usize {
        self.tool_successes
    }

    pub fn tool_failures(self) -> usize {
        self.tool_failures
    }

    pub fn interrupted_tools(self) -> usize {
        self.interrupted_tools
    }

    pub fn compaction_failures(self) -> usize {
        self.compaction_failures
    }
}

#[derive(Clone, Debug)]
pub struct TurnLayout {
    slots: Vec<Slot>,
    spans: Vec<TurnSpan>,
}

impl TurnLayout {
    pub fn new(conversation: &Conversation) -> Self {
        let messages = conversation.messages();
        let mut layout = Self { slots: vec![Slot::Plain; messages.len()], spans: Vec::new() };
        let mut start = 0;
        for (index, message) in messages.iter().enumerate() {
            if index > start && message.role() == Role::User {
                layout.push(messages, start, index);
                start = index;
            }
        }
        if start < messages.len() {
            layout.push(messages, start, messages.len());
        }
        layout
    }

    fn push(&mut self, messages: &[Message], start: usize, end: usize) {
        let turn = self.spans.len();
        let user = usize::from(messages[start].role() == Role::User);
        let reply = (start..end).rev().find(|index| messages[*index].role() == Role::Assistant);
        let mut work = (start + user..end).filter(|index| Some(*index) != reply);
        if let Some(summary) = work.next() {
            self.slots[summary] = Slot::Summary(turn);
            for index in work {
                self.slots[index] = Slot::Work(turn);
            }
        }
        let outcome = WorkOutcome::from_messages(&messages[start..end]);
        self.spans.push(TurnSpan::new(start, end, outcome));
    }

    pub fn slot(&self, index: usize) -> Slot {
        self.slots.get(index).copied().unwrap_or(Slot::Plain)
    }

    pub fn span(&self, turn: usize) -> Option<&TurnSpan> {
        self.spans.get(turn)
    }

    pub fn last(&self) -> Option<usize> {
        self.spans.len().checked_sub(1)
    }
}
