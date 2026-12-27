use std::time::Duration;

use gpui_kit::*;

use crate::pet::sprites::Clip;
use crate::pet::view::PetView;
use crate::pet::{PetActivity, PetSession};

const SLEEP_AFTER: Duration = Duration::from_secs(60);

impl PetView {
    pub fn sync(&mut self, sessions: Vec<PetSession>, cx: &mut Context<Self>) {
        self.sync_usage(&sessions, cx);
        let completed = sessions
            .iter()
            .filter(|session| {
                self.completions
                    .get(&session.id())
                    .is_some_and(|completion| session.completion() > *completion)
            })
            .max_by_key(|session| session.activity() == PetActivity::Failed)
            .copied();
        self.completions =
            sessions.iter().map(|session| (session.id(), session.completion())).collect();
        self.sessions = sessions;
        if self.window.is_none() || !self.visible {
            self.pending_completion = None;
        } else {
            if self.pending_completion.is_some_and(|pending| {
                !self.sessions.iter().any(|session| session.id() == pending.id())
            }) {
                self.pending_completion = None;
            }
            if let Some(completed) = completed
                && self.pending_completion.is_none_or(|pending| {
                    pending.activity() != PetActivity::Failed
                        || completed.activity() == PetActivity::Failed
                })
            {
                self.pending_completion = Some(completed);
            }
        }
        if let Some(session) = self.busy_session() {
            if self.target != Some(session.id()) {
                self.target = Some(session.id());
                cx.notify();
            }
            self.set_clip(busy_clip(session), false, cx);
            return;
        }
        if let Some(session) = self.pending_completion.take() {
            self.target = Some(session.id());
            let clip = if session.activity() == PetActivity::Failed {
                Clip::failed()
            } else {
                Clip::jumping()
            };
            self.set_clip(clip, true, cx);
            return;
        }
        if !self.transient && !self.dragging() && self.clip != Clip::sleep() {
            if !self.sessions.iter().any(|session| Some(session.id()) == self.target) {
                self.target = self.sessions.first().map(PetSession::id);
            }
            self.set_clip(Clip::idle(), false, cx);
        }
    }

    pub fn busy_session(&self) -> Option<PetSession> {
        self.sessions
            .iter()
            .filter(|session| {
                matches!(session.activity(), PetActivity::Waiting | PetActivity::Working)
            })
            .max_by_key(|session| {
                (session.activity() == PetActivity::Waiting, Some(session.id()) == self.target)
            })
            .copied()
    }

    pub fn set_clip(&mut self, clip: Clip, transient: bool, cx: &mut Context<Self>) {
        if self.clip == clip && !self.transient && !transient {
            return;
        }
        self.clip = clip;
        self.frame = 0;
        self.transient = transient;
        self.update_sleep_timer(cx);
        self.start_timer(cx);
        cx.notify();
    }

    fn settled_clip(&self) -> Clip {
        self.busy_session().map_or_else(Clip::idle, busy_clip)
    }

    pub fn settle(&mut self, cx: &mut Context<Self>) {
        let clip = self.settled_clip();
        self.set_clip(clip, false, cx);
    }

    fn end_transient(&mut self, cx: &mut Context<Self>) {
        self.transient = false;
        self.frame = 0;
        self.clip = self.settled_clip();
        self.update_sleep_timer(cx);
    }

    fn update_sleep_timer(&mut self, cx: &mut Context<Self>) {
        if self.clip == Clip::idle() {
            self.schedule_sleep(cx);
        } else {
            self.sleep_task = None;
        }
    }

    pub fn schedule_sleep(&mut self, cx: &mut Context<Self>) {
        self.sleep_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SLEEP_AFTER).await;
            let _ = this.update(cx, |this, cx| {
                if this.clip == Clip::idle()
                    && !this.transient
                    && !this.dragging()
                    && this.window.is_some()
                    && this.visible
                {
                    this.set_clip(Clip::sleep(), false, cx);
                }
            });
        }));
    }

    fn delay(&self, cx: &App) -> Duration {
        if cx.reduce_motion() { self.clip.total_duration() } else { self.clip.duration(self.frame) }
    }

    pub fn start_timer(&mut self, cx: &mut Context<Self>) {
        self.timer = None;
        if self.window.is_none() || !self.visible {
            return;
        }
        let mut delay = self.delay(cx);
        self.timer = Some(cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(delay).await;
                let next = weak.update(cx, |this, cx| {
                    this.window?;
                    if cx.reduce_motion() {
                        if this.transient {
                            this.end_transient(cx);
                            cx.notify();
                        }
                    } else {
                        this.frame += 1;
                        if this.frame == this.clip.frame_count() {
                            this.frame = 0;
                            if this.transient {
                                this.end_transient(cx);
                            }
                        }
                        cx.notify();
                    }
                    Some(this.delay(cx))
                });
                match next {
                    Ok(Some(next)) => delay = next,
                    _ => break,
                }
            }
        }));
    }
}

fn busy_clip(session: PetSession) -> Clip {
    match session.activity() {
        PetActivity::Waiting => Clip::waiting(),
        _ => Clip::running(),
    }
}
