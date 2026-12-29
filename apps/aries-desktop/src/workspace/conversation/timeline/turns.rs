use std::ops::Range;

use agent_client_protocol::v1::schema::{CompactionStatus, ToolCallStatus};

use crate::workspace::conversation::model::{Conversation, Message, Role};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Plain,
    FinalReply,
    Summary(usize),
    Work(usize),
}

#[derive(Clone, Debug)]
pub struct TurnSpan {
    steps: Option<Range<usize>>,
    outcome: WorkOutcome,
}

impl TurnSpan {
    fn new(steps: Option<Range<usize>>, outcome: WorkOutcome) -> Self {
        Self { steps, outcome }
    }

    pub fn steps(&self) -> Option<Range<usize>> {
        self.steps.clone()
    }

    pub fn outcome(&self) -> WorkOutcome {
        self.outcome
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct WorkOutcome {
    tool_successes: usize,
    tool_failures: usize,
    compaction_failures: usize,
}

impl WorkOutcome {
    fn from_messages(messages: &[Message]) -> Self {
        let mut outcome = Self::default();
        for message in messages {
            if let Some(tool) = message.tool_call() {
                match tool.status() {
                    Some(ToolCallStatus::Completed) => outcome.tool_successes += 1,
                    Some(ToolCallStatus::Failed) => outcome.tool_failures += 1,
                    _ => {},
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

    pub fn compaction_failures(self) -> usize {
        self.compaction_failures
    }
}

#[derive(Clone, Debug)]
pub struct TurnLayout {
    slots: Vec<Slot>,
    spans: Vec<TurnSpan>,
    live_steps: Option<Range<usize>>,
}

impl TurnLayout {
    pub fn new(conversation: &Conversation) -> Self {
        let messages = conversation.messages();
        let mut layout =
            Self { slots: vec![Slot::Plain; messages.len()], spans: Vec::new(), live_steps: None };
        let mut start = 0;
        for (index, message) in messages.iter().enumerate() {
            if index > start && message.role() == Role::User {
                layout.push(messages, start..index, false);
                start = index;
            }
        }
        if start < messages.len() {
            layout.push(messages, start..messages.len(), conversation.is_busy());
        }
        layout
    }

    fn push(&mut self, messages: &[Message], range: Range<usize>, live: bool) {
        let Range { start, end } = range;
        let turn = self.spans.len();
        let user = usize::from(messages[start].role() == Role::User);
        let reply = if live {
            (messages[end - 1].role() == Role::Assistant).then_some(end - 1)
        } else {
            (start..end).rev().find(|index| messages[*index].role() == Role::Assistant)
        };
        if !live && let Some(reply) = reply {
            self.slots[reply] = Slot::FinalReply;
        }
        let mut work = (start + user..end).filter(|index| Some(*index) != reply);
        let steps = work.next().map(|summary| {
            self.slots[summary] = Slot::Summary(turn);
            let mut last_step = summary;
            for index in work {
                self.slots[index] = Slot::Work(turn);
                last_step = index;
            }
            summary..last_step + 1
        });
        if live {
            self.live_steps = steps.clone();
        }
        let outcome = WorkOutcome::from_messages(&messages[start..end]);
        self.spans.push(TurnSpan::new(steps, outcome));
    }

    pub fn slot(&self, index: usize) -> Slot {
        self.slots.get(index).copied().unwrap_or(Slot::Plain)
    }

    pub fn span(&self, turn: usize) -> Option<&TurnSpan> {
        self.spans.get(turn)
    }

    pub fn live_steps(&self) -> Option<Range<usize>> {
        self.live_steps.clone()
    }

    pub fn last(&self) -> Option<usize> {
        self.spans.len().checked_sub(1)
    }
}
