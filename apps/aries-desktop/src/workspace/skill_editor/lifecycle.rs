use std::time::Duration;

use gpui_kit::*;

use crate::workspace::skill_editor::document::{load_skill, save_skill};
use crate::workspace::skill_editor::{SkillEditor, SkillEditorEvent, preview};

const AUTOSAVE_DELAY: Duration = Duration::from_millis(700);

pub fn subscribe_quit(cx: &mut Context<SkillEditor>) -> Subscription {
    cx.on_app_quit(|this, cx| {
        this._autosave_task = None;
        this.shutting_down = true;
        let task = this._task.take();
        let owner = cx.entity();
        let executor = cx.background_executor().clone();
        let mut app = cx.to_async();
        async move {
            if let Some(task) = task {
                task.await;
            }
            let snapshot = owner.update(&mut app, |this, cx| {
                let original = this.original.clone()?;
                let content = this.input.read(cx).value();
                (original != content).then(|| (this.location.clone(), original, content))
            });
            if let Some((location, original, content)) = snapshot {
                let result =
                    executor.spawn(async move { save_skill(&location, &original, &content) }).await;
                if let Err(error) = result {
                    crate::error::log("退出时无法保存 Skill", &error);
                }
            }
        }
    })
}

pub fn load(editor: &mut SkillEditor, window: &mut Window, cx: &mut Context<SkillEditor>) {
    if editor.pending {
        return;
    }
    editor.pending = true;
    editor.error = None;
    let location = editor.location.clone();
    let background = cx.background_executor().spawn(async move { load_skill(location) });
    editor._task = Some(cx.spawn_in(window, async move |this, cx| {
        let result = background.await;
        let _ = this.update_in(cx, |this, window, cx| {
            this.pending = false;
            match result {
                Ok((location, content)) => {
                    this.location = location;
                    this.preview = preview(&content);
                    this.original = Some(content.clone().into());
                    this.input.update(cx, |input, cx| {
                        input.set_value(content, window, cx);
                    });
                },
                Err(error) => this.error = Some(error),
            }
            cx.notify();
        });
    }));
    cx.notify();
}

pub fn schedule_save(editor: &mut SkillEditor, cx: &mut Context<SkillEditor>) {
    editor._autosave_task = None;
    if !editor.dirty || editor.closing || editor.shutting_down {
        return;
    }
    editor._autosave_task = Some(cx.spawn(async move |this, cx| {
        cx.background_executor().timer(AUTOSAVE_DELAY).await;
        let _ = this.update(cx, save);
    }));
}

pub fn save(editor: &mut SkillEditor, cx: &mut Context<SkillEditor>) {
    editor._autosave_task = None;
    if editor.pending || !editor.dirty {
        return;
    }
    let Some(original) = editor.original.clone() else { return };
    let content = editor.input.read(cx).value();
    editor.pending = true;
    editor.error = None;
    let location = editor.location.clone();
    let background = cx.background_executor().spawn(async move {
        let result = save_skill(&location, &original, &content);
        (content, result)
    });
    editor._task = Some(cx.spawn(async move |this, cx| {
        let (content, result) = background.await;
        let _ = this.update(cx, |this, cx| {
            this.pending = false;
            let changed = content != this.input.read(cx).value();
            let saved = match result {
                Ok(()) => {
                    this.original = Some(content);
                    this.dirty = changed;
                    true
                },
                Err(error) => {
                    crate::error::log("无法自动保存 Skill", &error);
                    this.error = Some(error);
                    false
                },
            };
            if !this.shutting_down {
                if saved {
                    cx.emit(SkillEditorEvent::saved());
                }
                if !saved && !changed {
                    this.closing = false;
                } else if this.closing {
                    if this.dirty {
                        save(this, cx);
                    } else {
                        cx.emit(SkillEditorEvent::closed());
                    }
                } else if changed {
                    schedule_save(this, cx);
                }
            }
            cx.notify();
        });
    }));
    cx.notify();
}

pub fn close(editor: &mut SkillEditor, cx: &mut Context<SkillEditor>) {
    if editor.pending || editor.dirty {
        editor.closing = true;
        save(editor, cx);
        cx.notify();
    } else {
        cx.emit(SkillEditorEvent::closed());
    }
}
