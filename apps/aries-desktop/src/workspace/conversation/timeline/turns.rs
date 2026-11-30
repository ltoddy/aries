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
    failures: usize,
}

impl TurnSpan {
    fn new(start: usize, end: usize, failures: usize) -> Self {
        Self { start, end, failures }
    }

    pub fn range(&self) -> Range<usize> {
        self.start..self.end
    }

    pub fn failures(&self) -> usize {
        self.failures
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
        let failures = (start..end).filter(|index| failed(&messages[*index])).count();
        self.spans.push(TurnSpan::new(start, end, failures));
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

fn failed(message: &Message) -> bool {
    if let Some(tool) = message.tool_call() {
        return tool.is_interrupted() || tool.call().status == ToolCallStatus::Failed;
    }
    message.compaction().is_some_and(|state| state.status == CompactionStatus::Failed)
}
