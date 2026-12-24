use std::ops::Range;
use std::path::PathBuf;

use agent_client_protocol::v1::schema::SessionId;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{InputEvent, Rope, TextareaState};
use gpui_kit::component::progress::ProgressCircle;
use gpui_kit::component::speech::{SpeechButton, SpeechError, SpeechEvent, SpeechState};
use gpui_kit::component::{Disableable, Sizable, h_flex};
use gpui_kit::*;

use crate::error::report;
use crate::i18n::session as text;
use crate::sensevoice::{self, Installation, Status};
use crate::workspace::SessionView;

pub fn button(view: &SessionView, cx: &Context<SessionView>) -> Option<AnyElement> {
    let session = view.execution().session_id()?;
    view.commands_available()
        .then(|| DictationButton::new(cx.weak_entity(), session.clone()).into_any_element())
}

#[derive(IntoElement)]
struct DictationButton {
    view: WeakEntity<SessionView>,
    session: SessionId,
}

impl DictationButton {
    fn new(view: WeakEntity<SessionView>, session: SessionId) -> Self {
        Self { view, session }
    }

    fn input(&self, cx: &App) -> Option<Entity<TextareaState>> {
        let view = self.view.upgrade()?;
        let view = view.read(cx);
        (view.execution().session_id() == Some(&self.session) && view.commands_available())
            .then(|| view.input().clone())
    }
}

impl RenderOnce for DictationButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let installation = cx.global::<Installation>();
        let download = || {
            Button::new("download-sensevoice")
                .small()
                .ghost()
                .on_click(|_, _, cx| Installation::download(cx))
        };
        match installation.status() {
            Status::Checking => {
                return Button::new("check-sensevoice")
                    .small()
                    .ghost()
                    .disabled(true)
                    .label(text::checking_model())
                    .into_any_element();
            },
            Status::Missing => {
                return download()
                    .label(text::download_model())
                    .tooltip(text::download_model_hint())
                    .into_any_element();
            },
            Status::Failed(reason) => {
                return download()
                    .label(text::retry_download())
                    .tooltip(reason.to_string())
                    .into_any_element();
            },
            Status::Downloading(percent) => {
                return h_flex()
                    .gap_1()
                    .text_sm()
                    .child(
                        ProgressCircle::new("sensevoice-progress")
                            .small()
                            .value(f32::from(*percent))
                            .accessibility_label(text::download_progress()),
                    )
                    .child(text::downloading(percent))
                    .into_any_element();
            },
            Status::Ready(_) => {},
        }
        let id =
            SharedString::from(format!("dictation:{}:{}", self.view.entity_id(), self.session));
        let dictation = window.use_keyed_state(id, cx, |window, cx| {
            let Status::Ready(model) = cx.global::<Installation>().status() else {
                unreachable!("dictation state is initialized only when the model is ready");
            };
            let model = model.clone();
            Dictation::new(self, model, window, cx)
        });
        SpeechButton::new(&dictation.read(cx).speech).small().into_any_element()
    }
}

struct Dictation {
    speech: Entity<SpeechState>,
    edit: Option<DictationEdit>,
}

impl Dictation {
    fn new(
        button: DictationButton,
        model: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let speech = cx.new(|cx| {
            SpeechState::new(cx)
                .system_fallback(false)
                .recognizer(sensevoice::recognizer(cx.weak_entity(), model))
                .stop_timeout(sensevoice::STOP_TIMEOUT)
        });
        if let Some(input) = button.input(cx) {
            cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) && this.edit.is_some() {
                    this.cancel(cx);
                }
            })
            .detach();
            cx.observe_in(&input, window, |this, _, window, cx| {
                if let Some(edit) = &this.edit
                    && !edit.reconcile(window, cx)
                {
                    this.cancel(cx);
                }
            })
            .detach();
        }
        cx.subscribe_in(&speech, window, move |this, _, event, window, cx| {
            let Some(input) = button.input(cx) else {
                this.discard(window, cx);
                this.cancel(cx);
                return;
            };
            match event {
                SpeechEvent::Started => {
                    this.edit = DictationEdit::start(input, cx);
                    if this.edit.is_none() {
                        this.cancel(cx);
                    }
                },
                SpeechEvent::Partial(text) => {
                    if let Some(edit) = &mut this.edit
                        && !edit.preview(text.as_str(), window, cx)
                    {
                        this.cancel(cx);
                    }
                },
                SpeechEvent::Final(text) => {
                    if let Some(edit) = this.edit.take() {
                        edit.finish(text.as_str(), window, cx);
                    }
                },
                SpeechEvent::Cancelled => this.discard(window, cx),
                SpeechEvent::Error(error) => {
                    this.discard(window, cx);
                    let title = match error {
                        SpeechError::PermissionDenied => text::microphone_permission(),
                        SpeechError::NoInputDevice => text::no_microphone(),
                        _ => text::dictation_failed(),
                    };
                    report(title.into(), error, window, cx);
                },
            }
        })
        .detach();
        cx.on_release_in(window, |this, window, cx| this.discard(window, cx)).detach();
        Self { speech, edit: None }
    }

    fn cancel(&mut self, cx: &mut App) {
        self.edit = None;
        self.speech.update(cx, |speech, cx| speech.cancel(cx));
    }

    fn discard(&mut self, window: &mut Window, cx: &mut App) {
        if let Some(edit) = self.edit.take() {
            edit.finish("", window, cx);
        }
    }
}

struct DictationEdit {
    input: Entity<TextareaState>,
    snapshot: Rope,
    selection: Range<usize>,
    reversed: bool,
    replaced: SharedString,
    marked: Option<Range<usize>>,
}

impl DictationEdit {
    fn start(input: Entity<TextareaState>, cx: &App) -> Option<Self> {
        let draft = input.read(cx);
        (!draft.is_composing()).then(|| Self {
            snapshot: draft.text().clone(),
            selection: draft.selected_range(),
            reversed: draft.is_selection_reversed(),
            replaced: draft.selected_value(),
            marked: None,
            input,
        })
    }

    fn reconcile(&self, window: &mut Window, cx: &mut App) -> bool {
        self.input.update(cx, |input, cx| {
            if input.text() != &self.snapshot || input.marked_text_range(window, cx) != self.marked
            {
                return false;
            }
            let Some(mark) = &self.marked else {
                return input.selected_range() == self.selection;
            };
            let Some(selection) = input.selected_text_range(false, window, cx) else {
                return false;
            };
            if selection.range == (mark.end..mark.end) {
                return true;
            }
            if selection.range.is_empty()
                || selection.range.start < mark.start
                || selection.range.end > mark.end
            {
                input.unmark_text(window, cx);
            }
            false
        })
    }

    fn preview(&mut self, text: impl AsRef<str>, window: &mut Window, cx: &mut App) -> bool {
        let text = text.as_ref();
        if !self.reconcile(window, cx) {
            return false;
        }
        (self.snapshot, self.marked) = self.input.update(cx, |input, cx| {
            if text.trim().is_empty() {
                self.restore(input, window, cx);
            } else {
                input.replace_and_mark_text_in_range(None, text, None, window, cx);
            }
            (input.text().clone(), input.marked_text_range(window, cx))
        });
        true
    }

    fn finish(self, text: impl AsRef<str>, window: &mut Window, cx: &mut App) {
        let text = text.as_ref();
        if !self.reconcile(window, cx) {
            return;
        }
        self.input.update(cx, |input, cx| {
            if text.trim().is_empty() {
                self.restore(input, window, cx);
            } else {
                input.replace_text_in_range(None, text, window, cx);
            }
        });
    }

    fn restore(
        &self,
        input: &mut TextareaState,
        window: &mut Window,
        cx: &mut Context<TextareaState>,
    ) {
        if self.marked.is_some() {
            input.replace_and_mark_text_in_range(None, &self.replaced, None, window, cx);
            input.unmark_text(window, cx);
            input.set_selected_range_with_direction(self.selection.clone(), self.reversed, cx);
        }
    }
}
