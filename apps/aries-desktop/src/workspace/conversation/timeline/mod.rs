use std::collections::{HashMap, HashSet};
use std::ops::Range;

use agent_client_protocol::v1::schema::{CompactionStatus, SessionId, SessionUpdate};
use gpui_kit::assets::IconName;
use gpui_kit::base::SelectableText;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::text::{TextView, TextViewState};
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::Language;
use crate::workspace::SessionView;
use crate::workspace::conversation::attachment::{Attachment, resource_uri};
use crate::workspace::conversation::media::MessageImages;
use crate::workspace::conversation::model::display::UpdateDisplay;
use crate::workspace::conversation::model::subagent::SubagentState;
use crate::workspace::conversation::model::{Conversation, Role};
use crate::workspace::conversation::subagent_message::SubagentMessage;
use crate::workspace::conversation::text::transcript_markdown;
use crate::workspace::conversation::thought_message::ThoughtMessage;
use crate::workspace::conversation::timeline::turns::TurnLayout;
use crate::workspace::conversation::timeline::user_anchors::UserAnchors;
use crate::workspace::conversation::tool_content::ToolDiffs;
use crate::workspace::conversation::tool_message::{MessageStatusIcon, ToolMessage};
use crate::workspace::conversation::user_message::UserMessage;
use crate::workspace::settings::palette::Palette;
use crate::{NextUserMessage, PreviousUserMessage};

fn user_message_target(
    anchors: impl DoubleEndedIterator<Item = usize>,
    current: usize,
    inside: bool,
    next: bool,
) -> Option<usize> {
    if next {
        anchors.into_iter().find(|index| *index > current)
    } else {
        anchors.into_iter().rev().find(|index| *index < current || (*index == current && inside))
    }
}

pub struct Timeline {
    list: ListState,
    user_anchors: Entity<UserAnchors>,
    markdown: HashMap<usize, Entity<TextViewState>>,
    event_displays: HashMap<usize, (String, String)>,
    language: Language,
    expanded_user_messages: HashSet<usize>,
    auto_expanded_user_message: Option<usize>,
    expanded_thoughts: HashSet<usize>,
    collapsed_streaming_thoughts: HashSet<usize>,
    expanded_turns: HashSet<usize>,
    collapsed_turns: HashSet<usize>,
    live_turn: Option<usize>,
    expanded_subagents: HashSet<SessionId>,
    idle_subagents: HashSet<SessionId>,
    images: MessageImages,
    tool_diffs: ToolDiffs,
}

impl Timeline {
    pub fn new(cx: &mut Context<SessionView>) -> Self {
        let list = ListState::new(0, ListAlignment::Bottom, px(600.));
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
            expanded_thoughts: HashSet::new(),
            collapsed_streaming_thoughts: HashSet::new(),
            expanded_turns: HashSet::new(),
            collapsed_turns: HashSet::new(),
            live_turn: None,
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
        self.expanded_thoughts.clear();
        self.collapsed_streaming_thoughts.clear();
        self.expanded_turns.clear();
        self.collapsed_turns.clear();
        self.live_turn = None;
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
    }
    pub fn turn_expanded(&self, turn: usize, live: bool) -> bool {
        if live {
            !self.collapsed_turns.contains(&turn)
        } else {
            self.expanded_turns.contains(&turn)
        }
    }

    pub fn toggle_turn(&mut self, turn: usize, live: bool, span: Range<usize>) {
        let toggled = if live { &mut self.collapsed_turns } else { &mut self.expanded_turns };
        if !toggled.remove(&turn) {
            toggled.insert(turn);
        }
        let count = self.list.item_count();
        let start = span.start.min(count);
        let end = span.end.min(count);
        if start < end {
            self.list.remeasure_items(start..end);
        }
    }
    pub fn toggle_diff(&mut self, index: usize, content_index: usize, cx: &mut App) {
        self.tool_diffs.toggle(index, content_index, cx);
        if index < self.list.item_count() {
            self.list.remeasure_items(index..index + 1);
        }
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

    fn user_message_target(&self, conversation: &Conversation, next: bool) -> Option<usize> {
        let offset = self.list.logical_scroll_top();
        let anchors = conversation
            .messages()
            .iter()
            .enumerate()
            .filter_map(|(index, message)| (message.role() == Role::User).then_some(index));
        user_message_target(anchors, offset.item_ix, offset.offset_in_item > px(0.), next)
    }

    pub fn jump_user_message(
        &mut self,
        conversation: &Conversation,
        next: bool,
        cx: &mut Context<SessionView>,
    ) {
        if let Some(item_ix) = self.user_message_target(conversation, next) {
            self.list.scroll_to(ListOffset { item_ix, offset_in_item: px(0.) });
            cx.notify();
        }
    }
}

mod items;
mod render;
mod system_audio;
mod turn_summary;
mod turns;
mod user_anchors;

impl Timeline {
    fn sync_live_turn(&mut self, conversation: &Conversation, layout: &TurnLayout) {
        let live = if conversation.is_busy() { layout.last() } else { None };
        if live == self.live_turn {
            return;
        }
        self.live_turn = live;
        let count = self.list.item_count();
        if count > 0 {
            self.list.remeasure_items(0..count);
        }
    }

    fn sync_timeline_items(&self, conversation: &Conversation) {
        let count = conversation.messages().len() + usize::from(conversation.error().is_some());
        let current = self.list.item_count();
        if current < count {
            self.list.splice(current..current, count - current);
        } else if current > count {
            self.list.splice(count..current, 0);
        }
    }
}
