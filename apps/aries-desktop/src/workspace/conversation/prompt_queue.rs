use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use agent_client_protocol::v1::schema::ContentBlock;
use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Placement, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::{
    AnyElement, App, Bounds, ClickEvent, FontWeight, Pixels, SharedString, Window, div,
};

use crate::copy::copy_button;
use crate::i18n::conversation as text;
use crate::workspace::conversation::draft::{Draft, PromptAttachment};
use crate::workspace::conversation::single_line;
use crate::workspace::settings::palette::Palette;

const MAX_QUEUED_PROMPTS: usize = 5;
const RESTORE_TOOLTIP_DELAY: Duration = Duration::from_millis(180);

static NEXT_QUEUE_ID: AtomicU64 = AtomicU64::new(1);
static NEXT_PROMPT_ID: AtomicU64 = AtomicU64::new(1);

pub struct PromptQueue {
    id: u64,
    prompts: Vec<QueuedPrompt>,
    expanded: bool,
    automatic: bool,
    send_source: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl PromptQueue {
    pub fn new() -> Self {
        Self {
            id: NEXT_QUEUE_ID.fetch_add(1, Ordering::Relaxed),
            prompts: Vec::new(),
            expanded: true,
            automatic: true,
            send_source: Rc::default(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.prompts.is_empty()
    }

    pub fn is_full(&self) -> bool {
        self.prompts.len() >= MAX_QUEUED_PROMPTS
    }

    pub fn push(&mut self, draft: Draft) -> bool {
        if self.is_full() {
            return false;
        }
        let (text, attachments) = draft.into_parts();
        if text.trim().is_empty() && attachments.is_empty() {
            return false;
        }
        self.prompts.push(QueuedPrompt::new(text, attachments));
        true
    }

    pub fn next_prompt(&self) -> Option<(u64, Vec<ContentBlock>)> {
        let prompt = self.prompts.first()?;
        let mut content = Vec::new();
        if !prompt.text.trim().is_empty() {
            content.push(ContentBlock::from(prompt.text.as_ref()));
        }
        content.extend(prompt.attachments.iter().map(|attachment| attachment.content().clone()));
        Some((prompt.id, content))
    }

    pub fn send_source(&self) -> Option<Bounds<Pixels>> {
        self.send_source.get()
    }

    pub fn pause(&mut self) {
        self.automatic = false;
    }

    pub fn resume(&mut self) {
        self.automatic = true;
    }

    pub fn is_automatic(&self) -> bool {
        self.automatic
    }

    pub fn toggle(&mut self) {
        self.expanded = !self.expanded;
    }

    pub fn attachments(&self, id: u64) -> Option<&[PromptAttachment]> {
        self.prompts
            .iter()
            .find(|prompt| prompt.id == id)
            .map(|prompt| prompt.attachments.as_slice())
    }

    pub fn remove(&mut self, id: u64) -> Option<Draft> {
        let ix = self.prompts.iter().position(|prompt| prompt.id == id)?;
        if ix == 0 && self.expanded {
            self.send_source.set(None);
        }
        let prompt = self.prompts.remove(ix);
        Some(Draft::new(prompt.text.to_string(), prompt.attachments))
    }

    pub fn render<Restore, Delete>(
        &self,
        running: bool,
        p: Palette,
        cx: &App,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_restore: impl Fn(u64) -> Restore,
        on_delete: impl Fn(u64) -> Delete,
    ) -> AnyElement
    where
        Restore: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        Delete: Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    {
        if self.is_empty() {
            return div().into_any_element();
        }
        let automatic = running && self.is_automatic();
        let measure_source = || {
            let send_source = self.send_source.clone();
            move |bounds: Vec<Bounds<Pixels>>, window: &mut Window, _: &mut App| {
                let mask = window.content_mask().bounds;
                send_source.set(bounds.first().filter(|bounds| bounds.intersects(&mask)).copied());
            }
        };
        div()
            .when(!self.expanded, |queue| queue.on_children_prepainted(measure_source()))
            .id(("prompt-queue", self.id))
            .w_full()
            .min_w_0()
            .flex_shrink_0()
            .flex()
            .flex_col()
            .rounded(cx.theme().radius_lg)
            .bg(p.bubble())
            .text_color(p.foreground())
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap_2()
                    .px_2()
                    .py_1()
                    .child(
                        div()
                            .flex_shrink_0()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(text::queue_count(self.prompts.len(), MAX_QUEUED_PROMPTS)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .whitespace_normal()
                            .text_xs()
                            .text_color(p.muted())
                            .child(if automatic {
                                text::queue_automatic()
                            } else {
                                text::queue_paused()
                            }),
                    )
                    .child(
                        Button::new(("toggle-prompt-queue", self.id))
                            .ghost()
                            .small()
                            .icon(if self.expanded {
                                IconName::ChevronUp
                            } else {
                                IconName::ChevronDown
                            })
                            .label(if self.expanded { text::collapse() } else { text::expand() })
                            .flex_shrink_0()
                            .accessibility_label(if self.expanded {
                                text::collapse_queue()
                            } else {
                                text::expand_queue()
                            })
                            .on_click(on_toggle),
                    ),
            )
            .when(self.expanded, |queue| {
                queue.child(
                    div()
                        .on_children_prepainted(measure_source())
                        .id(("prompt-queue-list", self.id))
                        .px_2()
                        .pb_2()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .children(self.prompts.iter().enumerate().map(|(ix, prompt)| {
                            prompt.render(ix + 1, p, on_restore(prompt.id), on_delete(prompt.id))
                        })),
                )
            })
            .into_any_element()
    }
}

impl Default for PromptQueue {
    fn default() -> Self {
        Self::new()
    }
}

struct QueuedPrompt {
    id: u64,
    text: SharedString,
    preview: SharedString,
    attachments: Vec<PromptAttachment>,
}

impl QueuedPrompt {
    fn new(text: String, attachments: Vec<PromptAttachment>) -> Self {
        let preview = single_line(&text).into();
        Self {
            id: NEXT_PROMPT_ID.fetch_add(1, Ordering::Relaxed),
            text: text.into(),
            preview,
            attachments,
        }
    }

    fn render(
        &self,
        position: usize,
        p: Palette,
        on_restore: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        on_delete: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> AnyElement {
        let id = self.id;
        let preview = if self.preview.is_empty() {
            text::attachment_count(self.attachments.len()).into()
        } else {
            self.preview.clone()
        };
        div()
            .id(("queued-prompt", id))
            .min_w_0()
            .flex()
            .items_center()
            .gap_2()
            .child(
                div()
                    .w_6()
                    .flex_shrink_0()
                    .text_xs()
                    .text_color(p.muted())
                    .child(position.to_string()),
            )
            .child(div().flex_1().min_w_0().truncate().text_sm().child(preview))
            .when(!self.attachments.is_empty() && !self.preview.is_empty(), |row| {
                row.child(
                    div()
                        .flex_shrink_0()
                        .text_xs()
                        .text_color(p.muted())
                        .child(text::attachment_count(self.attachments.len())),
                )
            })
            .when(!self.preview.is_empty(), |row| {
                row.child(
                    div().flex_shrink_0().child(
                        copy_button(
                            ("copy-queued-prompt", id),
                            self.text.clone(),
                            text::copy_queued_message(position),
                        )
                        .small(),
                    ),
                )
            })
            .child(
                Button::new(("remove-queued-prompt", id))
                    .outline()
                    .small()
                    .flex_shrink_0()
                    .icon(IconName::CornerDownLeft)
                    .tooltip(text::restore_queued())
                    .tooltip_show_delay(RESTORE_TOOLTIP_DELAY)
                    .tooltip_placement(Placement::Top)
                    .accessibility_label(text::restore_queued_message(position))
                    .on_click(on_restore),
            )
            .child(
                Button::new(("delete-queued-prompt", id))
                    .danger()
                    .outline()
                    .small()
                    .flex_shrink_0()
                    .icon(IconName::Trash)
                    .tooltip(text::delete_queued_message(position))
                    .accessibility_label(text::delete_queued_message(position))
                    .on_click(on_delete),
            )
            .into_any_element()
    }
}
