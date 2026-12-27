use gpui_kit::component::input::{EditorState, RopeExt};
use gpui_kit::*;
use url::Url;

use crate::i18n::tools as text;
use crate::workspace::files::file_view::autosave::subscribe_editor_changes;
use crate::workspace::files::file_view::document::{FileContent, read_file};
use crate::workspace::files::file_view::status::{EditorStatus, editor_tab_size, file_language};
use crate::workspace::files::file_view::{FileLoadState, FileView, OpenFile};

impl FileView {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let tab = editor_tab_size();
            EditorState::new(window, cx)
                .soft_wrap(false)
                .line_number(true)
                .tab_size(tab)
                .replaceable(true)
                .scroll_beyond_last_line(Some(0))
        });
        let status = EditorStatus::new(editor.read(cx));
        let change_subscription = subscribe_editor_changes(&editor, window, cx);
        let status_subscription = cx.observe(&editor, |this, editor, cx| {
            let status = EditorStatus::new(editor.read(cx));
            if this.status != status {
                this.status = status;
                cx.notify();
            }
        });
        Self {
            target: None,
            editor,
            state: FileLoadState::new(),
            focus_handle: cx.focus_handle(),
            revision: 0,
            load_task: None,
            feedback: None,
            document: None,
            image: None,
            dirty: false,
            saving: false,
            save_error: None,
            status,
            _subscriptions: vec![change_subscription, status_subscription],
            _save_task: None,
            auto_save_task: None,
            auto_save_paused: false,
            watch_task: None,
            watch_error: None,
            watch_identity: None,
            refresh_task: None,
            refresh_error: None,
            refresh_pending: false,
            refresh_revision: 0,
        }
    }

    pub fn retarget(&mut self, target: OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        if !self.is_ready() {
            self.open(target, window, cx);
            return;
        }
        if self.target.as_ref().is_none_or(|current| current.path() != target.path()) {
            if !self.is_dirty() {
                self.save_error = None;
            }
            self.refresh_error = None;
        }
        self.revision = self.revision.wrapping_add(1);
        self.refresh_task = None;
        self.refresh_pending = false;
        self.auto_save_task = None;
        let language = file_language(target.path());
        self.target = Some(target);
        self.editor.update(cx, |editor, cx| editor.set_highlighter(language, cx));
        self.start_watch(window, cx);
        self.refresh_from_disk(window, cx);
        cx.notify();
    }

    pub fn is_open(&self) -> bool {
        self.target.is_some()
    }

    pub fn target(&self) -> Option<&OpenFile> {
        self.target.as_ref()
    }

    pub fn open(&mut self, target: OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        self.revision = self.revision.wrapping_add(1);
        let revision = self.revision;
        let path = target.path().to_owned();
        self.load_task = None;
        self.refresh_task = None;
        self.refresh_error = None;
        self.refresh_pending = false;
        self.auto_save_task = None;
        self.auto_save_paused = false;
        self.feedback = None;
        self.save_error = None;
        self.document = None;
        self.image = None;
        self.dirty = false;
        self.target = Some(target);
        self.state = FileLoadState::loading();
        self.start_watch(window, cx);
        self.editor.update(cx, |editor, cx| {
            editor.set_readonly(true, cx);
            editor.close_search(cx);
            editor.set_value("", window, cx);
            editor.set_search_query("", true, cx);
            editor.close_search(cx);
        });
        self.focus_handle.focus(window, cx);
        let task = cx.background_spawn(async move { read_file(&path) });
        self.load_task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = task.await;
            let _ = cx.update(|window, cx| {
                this.update(cx, |this, cx| {
                    if this.revision != revision || !this.is_open() {
                        return;
                    }
                    match result {
                        Ok(FileContent::Text(document)) => {
                            let Some(target) = this.target.as_ref() else {
                                return;
                            };
                            let language = file_language(target.path());
                            let line = target.line();
                            let focus_editor = this.focus_handle.is_focused(window);
                            this.editor.update(cx, |editor, cx| {
                                editor.set_highlighter(language, cx);
                                editor.set_value(document.content.clone(), window, cx);
                                editor.set_readonly(false, cx);
                                if let Some(line) = line {
                                    let row = (line.get() - 1)
                                        .min(editor.text().lines_len().saturating_sub(1));
                                    let offset = editor.text().line_start_offset(row);
                                    editor.set_selected_range(offset..offset, cx);
                                }
                                if focus_editor {
                                    editor.focus(window, cx);
                                }
                            });
                            this.status = EditorStatus::new(this.editor.read(cx));
                            this.document = Some(document);
                            this.state = FileLoadState::text();
                        },
                        Ok(FileContent::Image(document)) => {
                            this.image = Some(document);
                            this.state = FileLoadState::image();
                        },
                        Err(error) => this.state = FileLoadState::failed(error),
                    }
                    if this.refresh_pending {
                        this.refresh_from_disk(window, cx);
                    }
                    cx.notify();
                })
            });
        }));
        cx.notify();
    }

    pub fn is_ready(&self) -> bool {
        self.state.is_text()
    }

    pub fn is_image(&self) -> bool {
        self.state.is_image()
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.state, FileLoadState::Loading)
    }

    pub fn has_error(&self) -> bool {
        matches!(self.state, FileLoadState::Failed(_))
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.state.is_text() {
            self.editor.update(cx, |editor, cx| editor.focus(window, cx));
        } else {
            self.focus_handle.focus(window, cx);
        }
    }

    pub fn reveal(&mut self, target: OpenFile, window: &mut Window, cx: &mut Context<Self>) {
        let Some(current) = self.target.as_mut() else {
            return;
        };
        if current.path() != target.path() {
            return;
        }
        current.line = target.line();
        if let Some(line) = current.line
            && self.state.is_text()
        {
            self.editor.update(cx, |editor, cx| {
                let row = (line.get() - 1).min(editor.text().lines_len().saturating_sub(1));
                let offset = editor.text().line_start_offset(row);
                editor.set_selected_range(offset..offset, cx);
            });
        }
        self.focus(window, cx);
        cx.notify();
    }

    pub fn reload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_dirty() || self.is_saving() {
            return;
        }
        self.reload_discarding(window, cx);
    }

    pub fn reload_discarding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        if let Some(target) = self.target.clone() {
            self.open(target, window, cx);
        }
    }

    pub fn search(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_open() || !self.state.is_text() {
            return;
        }
        self.editor.update(cx, |editor, cx| {
            editor.focus(window, cx);
            editor.open_search(false, cx);
        });
    }

    pub fn copy_all(&mut self, cx: &mut Context<Self>) {
        if !self.is_open() || !self.state.is_text() {
            return;
        }
        let text = self.editor.read(cx).text().to_string();
        cx.write_to_clipboard(ClipboardItem::new_string(text));
        self.feedback = Some(text::copied_contents);
        cx.notify();
    }

    pub fn navigate_match(&mut self, previous: bool, cx: &mut Context<Self>) {
        if !self.state.is_text() || !self.editor.read(cx).search_session().is_active() {
            return;
        }
        self.editor.update(cx, |editor, cx| {
            if previous {
                let _ = editor.previous_search_match(cx);
            } else {
                let _ = editor.next_search_match(cx);
            }
        });
    }

    pub fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editor.read(cx).search_session().open {
            self.editor.update(cx, |editor, cx| {
                editor.close_search(cx);
                editor.focus(window, cx);
            });
        }
    }

    pub fn open_externally(&mut self, cx: &mut Context<Self>) {
        let Some(target) = self.target.as_ref() else {
            return;
        };
        let Ok(url) = Url::from_file_path(target.path()) else {
            self.feedback = Some(text::file_link_failed);
            cx.notify();
            return;
        };
        cx.open_url(url.as_str());
    }
}
