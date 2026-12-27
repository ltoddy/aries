use std::path::PathBuf;

use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::component::resizable::ResizableState;
use gpui_kit::*;

use self::document::EditSkillError;

mod document;
mod lifecycle;
mod render;

#[derive(Clone, Default, PartialEq, Eq, Action)]
pub struct SaveSkill;

impl SaveSkill {
    pub fn new() -> Self {
        Self
    }
}

pub enum SkillEditorEvent {
    Saved,
    Closed,
}

impl SkillEditorEvent {
    fn saved() -> Self {
        Self::Saved
    }

    fn closed() -> Self {
        Self::Closed
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkdownModeKind {
    Editor,
    Split,
    Preview,
}

impl MarkdownModeKind {
    fn editor() -> Self {
        Self::Editor
    }

    fn split() -> Self {
        Self::Split
    }

    fn preview() -> Self {
        Self::Preview
    }
}

pub struct SkillEditor {
    location: PathBuf,
    original: Option<SharedString>,
    input: Entity<EditorState>,
    preview: SharedString,
    mode: MarkdownModeKind,
    layout: Entity<ResizableState>,
    focus_handle: FocusHandle,
    dirty: bool,
    pending: bool,
    closing: bool,
    shutting_down: bool,
    error: Option<EditSkillError>,
    _subscription: Subscription,
    _quit_subscription: Subscription,
    _task: Option<Task<()>>,
    _autosave_task: Option<Task<()>>,
}

impl EventEmitter<SkillEditorEvent> for SkillEditor {}

impl SkillEditor {
    pub fn new(location: impl Into<PathBuf>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = cx.new(|cx| EditorState::new(window, cx).language("markdown").soft_wrap(false));
        let subscription = cx.subscribe(&input, |this, input, event, cx| {
            if matches!(event, InputEvent::Change) {
                let content = input.read(cx).value();
                this.preview = preview(&content);
                this.dirty = this.original.as_ref().is_some_and(|original| *original != content);
                this.error = None;
                lifecycle::schedule_save(this, cx);
                cx.notify();
            }
        });
        let quit_subscription = lifecycle::subscribe_quit(cx);
        let mut this = Self {
            location: location.into(),
            original: None,
            input,
            preview: SharedString::default(),
            mode: MarkdownModeKind::split(),
            layout: cx.new(|_| ResizableState::default()),
            focus_handle: cx.focus_handle(),
            dirty: false,
            pending: false,
            closing: false,
            shutting_down: false,
            error: None,
            _subscription: subscription,
            _quit_subscription: quit_subscription,
            _task: None,
            _autosave_task: None,
        };
        lifecycle::load(&mut this, window, cx);
        this
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.mode == MarkdownModeKind::Preview {
            self.focus_handle.focus(window, cx);
        } else {
            self.input.update(cx, |input, cx| input.focus(window, cx));
        }
    }
}

fn preview(content: impl AsRef<str>) -> SharedString {
    let content = content.as_ref();
    content
        .strip_prefix("---\n")
        .and_then(|content| content.split_once("\n---\n"))
        .map_or(content, |(_, body)| body)
        .to_owned()
        .into()
}
