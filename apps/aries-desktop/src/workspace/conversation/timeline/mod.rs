use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;
use std::rc::Rc;

use agent_client_protocol::v1::schema::{CompactionStatus, SessionId, SessionUpdate};
use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{ActiveTheme, Icon};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

pub use self::subagent_send::SubagentSend;
use crate::i18n::Language;
use crate::workspace::SessionView;
use crate::workspace::conversation::attachment::{Attachment, resource_uri};
use crate::workspace::conversation::media::MessageImages;
use crate::workspace::conversation::model::display::UpdateDisplay;
use crate::workspace::conversation::model::subagent::SubagentState;
use crate::workspace::conversation::model::{Conversation, Role};
use crate::workspace::conversation::subagent_link::SubagentLink;
use crate::workspace::conversation::subagent_message::SubagentMessage;
use crate::workspace::conversation::text::transcript_markdown;
use crate::workspace::conversation::thought_message::ThoughtMessage;
use crate::workspace::conversation::timeline::user_anchors::UserAnchors;
use crate::workspace::conversation::tool_content::ToolDiffs;
use crate::workspace::conversation::tool_message::{MessageStatusIcon, ToolMessage};
use crate::workspace::conversation::user_message::{SendAnimation, UserMessage};
use crate::workspace::settings::palette::Palette;

pub struct Timeline {
    list: ListState,
    user_anchors: Entity<UserAnchors>,
    markdown: HashMap<usize, Entity<TextViewState>>,
    event_displays: HashMap<usize, (String, String)>,
    language: Language,
    expanded_user_messages: HashSet<usize>,
    auto_expanded_user_message: Option<usize>,
    send_animation: Option<SendAnimation>,
    subagent_sends: VecDeque<Rc<SubagentSend>>,
    subagent_link: Option<Rc<SubagentLink>>,
    expanded_thoughts: HashSet<usize>,
    collapsed_streaming_thoughts: HashSet<usize>,
    completed_steps: HashMap<usize, CompletedSteps>,
    collapsed_turns: HashSet<usize>,
    pending_summary: Option<usize>,
    live_steps: Option<Range<usize>>,
    live_scroll: ScrollHandle,
    expanded_subagents: HashSet<SessionId>,
    idle_subagents: HashSet<SessionId>,
    images: MessageImages,
    tool_diffs: ToolDiffs,
}

struct CompletedSteps {
    range: Range<usize>,
    scroll: ScrollHandle,
    full: bool,
    overflowing: bool,
}

impl CompletedSteps {
    fn new(range: Range<usize>) -> Self {
        Self { range, scroll: ScrollHandle::new(), full: false, overflowing: false }
    }
}

impl Timeline {
    pub fn new(cx: &mut Context<SessionView>) -> Self {
        let list = ListState::new(0, ListAlignment::Top, px(600.));
        list.set_follow_mode(FollowMode::Tail);
        let view = cx.weak_entity();
        let user_anchors = cx.new(|_| UserAnchors::new(view.clone(), list.clone()));
        list.set_scroll_handler(move |_, _, cx| {
            let _ = view.update(cx, |_, cx| cx.notify());
        });
        Self {
            list,
            user_anchors,
            markdown: HashMap::new(),
            event_displays: HashMap::new(),
            language: Language::current(),
            expanded_user_messages: HashSet::new(),
            auto_expanded_user_message: None,
            send_animation: None,
            subagent_sends: VecDeque::new(),
            subagent_link: None,
            expanded_thoughts: HashSet::new(),
            collapsed_streaming_thoughts: HashSet::new(),
            completed_steps: HashMap::new(),
            collapsed_turns: HashSet::new(),
            pending_summary: None,
            live_steps: None,
            live_scroll: ScrollHandle::new(),
            expanded_subagents: HashSet::new(),
            idle_subagents: HashSet::new(),
            images: MessageImages::new(),
            tool_diffs: ToolDiffs::new(),
        }
    }
    pub fn list(&self) -> &ListState {
        &self.list
    }
    pub fn reset(&mut self) {
        self.markdown.clear();
        self.event_displays.clear();
        self.expanded_user_messages.clear();
        self.auto_expanded_user_message = None;
        self.send_animation = None;
        self.cancel_subagent_sends();
        self.subagent_link = None;
        self.expanded_thoughts.clear();
        self.collapsed_streaming_thoughts.clear();
        self.completed_steps.clear();
        self.collapsed_turns.clear();
        self.pending_summary = None;
        self.live_steps = None;
        self.live_scroll = ScrollHandle::new();
        self.expanded_subagents.clear();
        self.idle_subagents.clear();
        self.tool_diffs.clear();
        self.images.rebuild_images();
        self.list.reset(0);
        self.list.set_follow_mode(FollowMode::Tail);
    }
    pub fn cache_message_images(&mut self, index: usize, conversation: &Conversation) {
        self.images.cache_message_images(index, &conversation.messages()[index]);
    }
    pub fn rebuild_images(&mut self) {
        self.images.rebuild_images();
    }
    pub fn cache_tool_diffs(&mut self, index: usize, conversation: &Conversation, cx: &mut App) {
        self.tool_diffs.cache_tool_diffs(index, conversation, cx);
    }
    pub fn rebuild_tool_diffs(&mut self, conversation: &Conversation, cx: &mut App) {
        self.tool_diffs.rebuild_tool_diffs(conversation, cx);
    }
    pub fn expand_new_user_message(&mut self, index: usize) {
        let previous = self.auto_expanded_user_message.replace(index);
        let count = self.list.item_count();
        for index in previous.into_iter().chain(std::iter::once(index)) {
            if index < count {
                self.list.remeasure_items(index..index + 1);
            }
        }
    }
    pub fn animate_send(&mut self, index: usize, source: Bounds<Pixels>, cx: &App) {
        self.send_animation = Some(SendAnimation::new(index, source, cx));
    }
    fn is_user_message_expanded(&self, index: usize) -> bool {
        self.auto_expanded_user_message == Some(index)
            || self.expanded_user_messages.contains(&index)
    }
    pub fn toggle_user_message(&mut self, index: usize) {
        if index >= self.list.item_count() {
            return;
        }
        self.list.pause_following_tail();
        if self.is_user_message_expanded(index) {
            if self.auto_expanded_user_message == Some(index) {
                self.auto_expanded_user_message = None;
            }
            self.expanded_user_messages.remove(&index);
            if self.list.logical_scroll_top().item_ix == index {
                self.list.scroll_to_reveal_item(index);
            }
        } else {
            self.expanded_user_messages.insert(index);
        }
        self.list.remeasure_items(index..index + 1);
    }
    pub fn toggle_thought(&mut self, index: usize, conversation: &Conversation) {
        let toggled = if conversation.is_streaming(index) {
            &mut self.collapsed_streaming_thoughts
        } else {
            &mut self.expanded_thoughts
        };
        if !toggled.remove(&index) {
            toggled.insert(index);
        }
        self.remeasure_message(index);
    }
    fn turn_expanded(&self, turn: usize, live: bool) -> bool {
        if live {
            !self.collapsed_turns.contains(&turn)
        } else {
            self.completed_steps.contains_key(&turn)
        }
    }

    fn toggle_turn(&mut self, turn: usize, live: bool, steps: Range<usize>) {
        let row = steps.start;
        if live {
            if !self.collapsed_turns.remove(&turn) {
                self.collapsed_turns.insert(turn);
            }
        } else {
            self.list.pause_following_tail();
            if self.completed_steps.remove(&turn).is_none() {
                self.completed_steps.insert(turn, CompletedSteps::new(steps));
            }
        }
        self.remeasure_row(row);
    }

    fn toggle_full_steps(&mut self, turn: usize) {
        if let Some(steps) = self.completed_steps.get_mut(&turn) {
            self.list.pause_following_tail();
            steps.full = !steps.full;
            let row = steps.range.start;
            self.remeasure_row(row);
        }
    }

    fn set_steps_overflowing(&mut self, turn: usize, overflowing: bool) -> bool {
        let Some(steps) = self.completed_steps.get_mut(&turn) else {
            return false;
        };
        if steps.full || steps.overflowing == overflowing {
            return false;
        }
        steps.overflowing = overflowing;
        let row = steps.range.start;
        self.remeasure_row(row);
        true
    }
    pub fn toggle_diff(&mut self, index: usize, content_index: usize, cx: &mut App) {
        self.tool_diffs.toggle(index, content_index, cx);
        self.remeasure_message(index);
    }
    pub fn sync_subagent(&mut self, subagent: &SubagentState) {
        let id = subagent.session_id();
        if subagent.is_idle() {
            if self.idle_subagents.insert(id.clone()) {
                self.expanded_subagents.remove(id);
            }
        } else {
            self.idle_subagents.remove(id);
        }
    }

    pub fn toggle_subagent(&mut self, id: &SessionId) {
        if !self.expanded_subagents.remove(id) {
            self.expanded_subagents.insert(id.clone());
        }
    }
}

mod items;
mod render;
mod subagent_send;
mod system_audio;
mod turn_summary;
mod turns;
mod user_anchors;

impl Timeline {
    fn sync_live_steps(&mut self, steps: Option<Range<usize>>) {
        if self.live_steps == steps {
            return;
        }
        let previous = std::mem::replace(&mut self.live_steps, steps);
        let start = self.live_steps.as_ref().map(|steps| steps.start);
        if previous.as_ref().map(|steps| steps.start) != start {
            self.live_scroll = ScrollHandle::new();
        }
        match (previous, self.live_steps.as_ref()) {
            (Some(previous), Some(current)) if previous.start == current.start => {
                let changed = previous.end.min(current.end)..previous.end.max(current.end);
                self.list.remeasure_items(changed);
            },
            (Some(previous), _) => self.list.remeasure_items(previous),
            _ => {},
        }
        if let Some(start) = start {
            self.remeasure_message(start);
        }
    }

    pub fn remeasure_message(&self, index: usize) {
        let row = self
            .live_steps
            .as_ref()
            .filter(|steps| steps.contains(&index))
            .map_or(index, |steps| steps.start);
        self.remeasure_row(row);
        if let Some(steps) = self
            .completed_steps
            .values()
            .find(|steps| steps.range.start != row && steps.range.contains(&index))
        {
            self.remeasure_row(steps.range.start);
        }
    }

    fn remeasure_row(&self, row: usize) {
        if row < self.list.item_count() {
            self.list.remeasure_items(row..row + 1);
        }
    }

    fn sync_timeline_items(&mut self, conversation: &Conversation, pending_summary: Option<usize>) {
        let count = conversation.messages().len() + usize::from(conversation.error().is_some());
        let count = pending_summary.map_or(count, |row| count.max(row + 1));
        let current = self.list.item_count();
        if current < count {
            self.list.splice(current..current, count - current);
        } else if current > count {
            self.list.splice(count..current, 0);
        }
        if self.pending_summary != pending_summary {
            let previous = std::mem::replace(&mut self.pending_summary, pending_summary);
            for row in previous.into_iter().chain(pending_summary) {
                self.remeasure_row(row);
            }
        }
    }
}
