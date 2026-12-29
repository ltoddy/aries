use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Placement, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::conversation as text;
use crate::workspace::SessionView;
use crate::workspace::conversation::model::{Conversation, Role};
use crate::workspace::conversation::timeline::system_audio::{BAND_COUNT, Spectrum, SystemAudio};

const PREVIEW_LIMIT: usize = 300;
const SAMPLE_INTERVAL: Duration = Duration::from_millis(33);
const PULSE_STEPS: f32 = 24.0;

#[derive(PartialEq, Eq)]
struct Anchor {
    item_ix: usize,
    preview: String,
}

impl Anchor {
    fn new(item_ix: usize, message: impl AsRef<str>) -> Self {
        let message = message.as_ref();
        let mut chars = message.trim().chars();
        let mut preview: String = chars.by_ref().take(PREVIEW_LIMIT).collect();
        if chars.next().is_some() {
            preview.push('…');
        }
        Self { item_ix, preview }
    }

    fn new_offset(&self) -> ListOffset {
        ListOffset { item_ix: self.item_ix, offset_in_item: px(0.) }
    }
}

struct AnchorAudioUnavailable;

impl Global for AnchorAudioUnavailable {}

impl AnchorAudioUnavailable {
    fn mark(cx: &mut App) {
        cx.set_global(Self);
        cx.refresh_windows();
    }
}

struct AudioAnimation {
    _task: Task<()>,
    envelope: Spectrum,
}

impl AudioAnimation {
    fn new(task: Task<()>) -> Self {
        Self { _task: task, envelope: [0.0; BAND_COUNT] }
    }

    fn sample(&mut self, spectrum: Spectrum) -> bool {
        let mut changed = false;
        for (level, target) in self.envelope.iter_mut().zip(spectrum) {
            let previous = (*level * PULSE_STEPS).round();
            let rate = if target > *level { 0.80 } else { 0.28 };
            *level += (target - *level) * rate;
            changed |= previous != (*level * PULSE_STEPS).round();
        }
        changed
    }

    fn pulse(&self, row_from_bottom: usize, rows: usize) -> f32 {
        let bands = &self.envelope;
        let level = if rows <= BAND_COUNT {
            let start = row_from_bottom * BAND_COUNT / rows;
            let end = (row_from_bottom + 1) * BAND_COUNT / rows;
            bands[start..end].iter().copied().fold(0.0, f32::max)
        } else {
            let position = row_from_bottom as f32 * (BAND_COUNT - 1) as f32 / (rows - 1) as f32;
            let low = position.floor() as usize;
            let high = (low + 1).min(BAND_COUNT - 1);
            bands[low] + (bands[high] - bands[low]) * position.fract()
        };
        (level * PULSE_STEPS).round() / PULSE_STEPS
    }
}

pub struct UserAnchors {
    session: WeakEntity<SessionView>,
    timeline: ListState,
    scroll: UniformListScrollHandle,
    anchors: Vec<Anchor>,
    current: Option<usize>,
    audio: Option<AudioAnimation>,
}

impl UserAnchors {
    pub fn new(session: WeakEntity<SessionView>, timeline: ListState) -> Self {
        Self {
            session,
            timeline,
            scroll: UniformListScrollHandle::new(),
            anchors: Vec::new(),
            current: None,
            audio: None,
        }
    }

    pub fn sync(&mut self, conversation: &Conversation, cx: &mut Context<Self>) -> bool {
        let anchors: Vec<_> = conversation
            .messages()
            .iter()
            .enumerate()
            .filter(|(_, message)| message.role() == Role::User)
            .map(|(index, message)| Anchor::new(index, message.text()))
            .collect();
        let current = if anchors.is_empty() {
            None
        } else if self.timeline.is_following_tail() {
            Some(anchors.len() - 1)
        } else {
            let top = self.timeline.logical_scroll_top().item_ix;
            Some(anchors.partition_point(|anchor| anchor.item_ix <= top).saturating_sub(1))
        };
        if self.current != current || self.anchors != anchors {
            if self.current != current
                && let Some(index) = current
            {
                self.scroll.scroll_to_item(index, ScrollStrategy::Center);
            }
            self.current = current;
            self.anchors = anchors;
            if current.is_none() {
                self.audio = None;
            }
            cx.notify();
        }
        current.is_some()
    }

    fn can_meter(&self, cx: &App) -> bool {
        !cx.has_global::<AnchorAudioUnavailable>()
            && SystemAudio::is_supported()
            && self.current.is_some()
            && !cx.reduce_motion()
            && self.session.upgrade().is_some_and(|session| {
                session.read(cx).tab_host().is_none_or(|host| {
                    host.upgrade()
                        .is_some_and(|host| host.read(cx).is_active_session(&self.session))
                })
            })
    }

    fn ensure_audio(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.audio.is_some() || !self.can_meter(cx) {
            return;
        }
        let start = cx.background_spawn(async { SystemAudio::start() });
        let task = cx.spawn_in(window, async move |view, cx| {
            let Ok(mut audio) = start.await else {
                let _ = view.update_in(cx, |view, _, cx| {
                    view.audio = None;
                    AnchorAudioUnavailable::mark(cx);
                });
                return;
            };
            loop {
                let spectrum;
                (audio, spectrum) = cx
                    .background_executor()
                    .spawn(async move {
                        let spectrum = audio.spectrum();
                        (audio, spectrum)
                    })
                    .await;
                let active = view.update_in(cx, |view, _, cx| {
                    if !view.can_meter(cx) {
                        view.audio = None;
                        cx.notify();
                        return false;
                    }
                    let Some(animation) = &mut view.audio else { return false };
                    if animation.sample(spectrum) {
                        cx.notify();
                    }
                    true
                });
                if !matches!(active, Ok(true)) {
                    break;
                }
                cx.background_executor().timer(SAMPLE_INTERVAL).await;
            }
        });
        self.audio = Some(AudioAnimation::new(task));
    }
}

impl Render for UserAnchors {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.ensure_audio(window, cx);
        div()
            .id("user-anchors")
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w_8()
            .py_2()
            .flex()
            .flex_col()
            .items_center()
            .child(div().flex_1().flex_grow(2.))
            .child(
                uniform_list(
                    "anchor-marks",
                    self.anchors.len(),
                    cx.processor(|view, range: std::ops::Range<usize>, _, cx| {
                        let rows = range.len();
                        let end = range.end;
                        let current = view.current;
                        let foreground = cx.theme().foreground;
                        let muted = cx.theme().muted_foreground;
                        range
                            .map(|index| {
                                let anchor = &view.anchors[index];
                                let selected = current == Some(index);
                                let pulse = view
                                    .audio
                                    .as_ref()
                                    .map_or(0.0, |audio| audio.pulse(end - 1 - index, rows));
                                let width = if selected { 0.90 } else { 0.50 } + pulse * 0.85;
                                let height = if selected { 0.17 } else { 0.125 };
                                let item_ix = anchor.item_ix;
                                let offset = anchor.new_offset();
                                let group = SharedString::from(format!("user-anchor-{item_ix}"));
                                let preview = if anchor.preview.is_empty() {
                                    text::user_message()
                                } else {
                                    &anchor.preview
                                };
                                Button::new(("user-anchor", item_ix))
                                    .ghost()
                                    .xsmall()
                                    .group(group.clone())
                                    .h_3()
                                    .w_full()
                                    .p_0()
                                    .rounded(cx.theme().radius)
                                    .accessibility_label(text::jump_to_message(index + 1))
                                    .tooltip_show_delay(Duration::from_millis(180))
                                    .tooltip_placement(Placement::Right)
                                    .tooltip(preview.to_owned())
                                    .on_click(cx.listener(move |view, _, _, cx| {
                                        view.timeline.scroll_to(offset);
                                        let _ = view.session.update(cx, |_, cx| cx.notify());
                                    }))
                                    .child(
                                        div()
                                            .w(rems(width))
                                            .h(rems(height))
                                            .rounded_full()
                                            .bg(if selected {
                                                foreground
                                            } else {
                                                muted.opacity(0.62)
                                            })
                                            .group_hover(group, |style| {
                                                style.w(rems(width + 0.20)).bg(foreground)
                                            }),
                                    )
                            })
                            .collect()
                    }),
                )
                .with_sizing_behavior(ListSizingBehavior::Infer)
                .track_scroll(&self.scroll)
                .w_full()
                .min_h_0(),
            )
            .child(div().flex_1().flex_grow(3.))
    }
}
