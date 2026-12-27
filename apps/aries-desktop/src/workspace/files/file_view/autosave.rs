use gpui_kit::component::input::{EditorState, InputEvent};
use gpui_kit::{AppContext, Context, Entity, Subscription, Window};

use crate::workspace::files::file_view::document::save_document;
use crate::workspace::files::file_view::{AUTO_SAVE_DELAY, FileView};

pub fn subscribe_editor_changes(
    editor: &Entity<EditorState>,
    window: &mut Window,
    cx: &mut Context<FileView>,
) -> Subscription {
    cx.subscribe_in(editor, window, |this, editor, event, window, cx| {
        if matches!(event, InputEvent::Blur) {
            if this.auto_save_available() {
                this.save(window, cx);
            }
            return;
        }
        if !matches!(event, InputEvent::Change) || !this.is_ready() {
            return;
        }
        let content = editor.read(cx).value();
        let dirty = this.document.as_ref().is_some_and(|document| document.content != content);
        let changed = this.dirty != dirty || this.feedback.is_some();
        let reverted_after_failure = this.dirty && !dirty && this.save_error.is_some();
        this.dirty = dirty;
        this.feedback = None;
        if reverted_after_failure {
            this.refresh_from_disk(window, cx);
        } else {
            this.schedule_auto_save(window, cx);
        }
        if changed {
            cx.notify();
        }
    })
}

impl FileView {
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn is_saving(&self) -> bool {
        self.saving
    }

    pub fn save_error(&self) -> Option<&str> {
        self.save_error.as_deref()
    }

    fn auto_save_available(&self) -> bool {
        !self.auto_save_paused
            && self.is_ready()
            && self.dirty
            && !self.saving
            && self.save_error.is_none()
            && self.refresh_error.is_none()
            && self.refresh_task.is_none()
            && !self.refresh_pending
    }

    pub fn schedule_auto_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.auto_save_task = None;
        if !self.auto_save_available() {
            return;
        }
        let revision = self.revision;
        self.auto_save_task = Some(cx.spawn_in(window, async move |this, cx| {
            cx.background_executor().timer(AUTO_SAVE_DELAY).await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.revision == revision && this.auto_save_available() {
                    this.save(window, cx);
                }
            });
        }));
    }

    pub fn pause_auto_save(&mut self) {
        self.auto_save_paused = true;
        self.auto_save_task = None;
    }

    pub fn resume_auto_save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.auto_save_paused = false;
        self.schedule_auto_save(window, cx);
    }

    pub fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_saving() || !self.is_ready() || !self.is_dirty() {
            return;
        }
        let Some(document) = self.document.clone() else {
            return;
        };
        let Some(target) = self.target.as_ref() else {
            return;
        };
        self.auto_save_task = None;
        let path = target.path().to_owned();
        let content = self.editor.read(cx).value();
        let revision = self.revision;
        self.saving = true;
        self.save_error = None;
        self.feedback = None;
        let background =
            cx.background_spawn(async move { save_document(&path, &document, content) });
        self._save_task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = background.await;
            let _ = this.update_in(cx, |this, window, cx| {
                if this.revision != revision {
                    return;
                }
                this.saving = false;
                let content = this.editor.read(cx).value();
                match result {
                    Ok(document) => {
                        this.dirty = document.content != content;
                        this.document = Some(document);
                        this.refresh_pending = true;
                    },
                    Err(error) => {
                        this.dirty = this
                            .document
                            .as_ref()
                            .is_some_and(|document| document.content != content);
                        if this.dirty {
                            this.save_error = Some(error.to_string());
                        } else {
                            this.refresh_pending |= error.should_refresh();
                        }
                    },
                }
                if this.refresh_pending {
                    this.refresh_from_disk(window, cx);
                }
                cx.notify();
            });
        }));
        cx.notify();
    }
}
