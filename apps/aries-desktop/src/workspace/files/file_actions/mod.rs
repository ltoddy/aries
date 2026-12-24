use std::io;
use std::path::{Path, PathBuf};

use gpui_kit::component::WindowExt;
use gpui_kit::component::dialog::DialogId;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::*;
use gpui_kit::*;
use thiserror::Error;

use crate::i18n::tools as text;

mod form;
mod fs;
mod prepare;

use self::prepare::PreparedAction;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileCommand {
    CreateFile { root: PathBuf, parent: PathBuf },
    CreateDirectory { root: PathBuf, parent: PathBuf },
    Rename { root: PathBuf, path: PathBuf },
    Delete { root: PathBuf, path: PathBuf },
}

impl FileCommand {
    pub fn create_file(root: impl Into<PathBuf>, parent: impl Into<PathBuf>) -> Self {
        Self::CreateFile { root: root.into(), parent: parent.into() }
    }

    pub fn create_directory(root: impl Into<PathBuf>, parent: impl Into<PathBuf>) -> Self {
        Self::CreateDirectory { root: root.into(), parent: parent.into() }
    }

    pub fn rename(root: impl Into<PathBuf>, path: impl Into<PathBuf>) -> Self {
        Self::Rename { root: root.into(), path: path.into() }
    }

    pub fn delete(root: impl Into<PathBuf>, path: impl Into<PathBuf>) -> Self {
        Self::Delete { root: root.into(), path: path.into() }
    }

    fn title(&self) -> String {
        match self {
            Self::CreateFile { .. } => text::new_file().into(),
            Self::CreateDirectory { .. } => text::new_folder().into(),
            Self::Rename { path, .. } => text::rename_item(display_name(path)),
            Self::Delete { path, .. } => text::delete_item(display_name(path)),
        }
    }

    fn label(&self) -> &'static str {
        match self {
            Self::Rename { .. } => text::rename(),
            Self::Delete { .. } => text::permanent_delete(),
            Self::CreateFile { .. } | Self::CreateDirectory { .. } => text::create(),
        }
    }

    fn path(&self) -> &Path {
        match self {
            Self::Rename { path, .. } | Self::Delete { path, .. } => path,
            Self::CreateFile { parent, .. } | Self::CreateDirectory { parent, .. } => parent,
        }
    }

    fn is_delete(&self) -> bool {
        matches!(self, Self::Delete { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileActionEvent {
    Created(PathBuf),
    Renamed { from: PathBuf, to: PathBuf },
    Deleted(PathBuf),
    Refresh(PathBuf),
}

impl FileActionEvent {
    pub fn created(path: impl Into<PathBuf>) -> Self {
        Self::Created(path.into())
    }

    pub fn renamed(from: impl Into<PathBuf>, to: impl Into<PathBuf>) -> Self {
        Self::Renamed { from: from.into(), to: to.into() }
    }

    pub fn deleted(path: impl Into<PathBuf>) -> Self {
        Self::Deleted(path.into())
    }

    pub fn refresh(path: impl Into<PathBuf>) -> Self {
        Self::Refresh(path.into())
    }
}

#[derive(Debug, Error)]
enum FileActionError {
    #[error("{}", text::file_operation_failed(path.display(), source))]
    Io { path: PathBuf, source: io::Error },
    #[error("{}", text::invalid_name(.0))]
    InvalidName(&'static str),
    #[error("{}", text::operation_refused(.0))]
    Refused(String),
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    #[error("{}", text::unsupported_operation(.0))]
    Unsupported(&'static str),
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    #[error("{}", text::partial_deletion(path.display(), source))]
    PartialDelete { path: PathBuf, source: io::Error },
}

impl FileActionError {
    fn io(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io { path: path.into(), source }
    }

    fn invalid_name(reason: &'static str) -> Self {
        Self::InvalidName(reason)
    }

    fn refused(reason: impl Into<String>) -> Self {
        Self::Refused(reason.into())
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    fn unsupported(reason: &'static str) -> Self {
        Self::Unsupported(reason)
    }

    #[cfg(any(target_os = "macos", target_os = "linux"))]
    fn partial_delete(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::PartialDelete { path: path.into(), source }
    }
}

struct FileActionForm {
    revision: u64,
    dialog_id: DialogId,
    focus_scope: Option<FocusHandle>,
    command: FileCommand,
    prepared: Option<PreparedAction>,
    input: Option<Entity<InputState>>,
    _subscription: Option<Subscription>,
}

impl FileActionForm {
    fn open(
        revision: u64,
        command: FileCommand,
        input: Option<Entity<InputState>>,
        window: &mut Window,
        cx: &mut Context<FileActions>,
    ) -> Self {
        let owner = cx.weak_entity();
        let dialog_id = window.open_dialog(cx, move |dialog, _, cx| {
            let Some(entity) = owner.upgrade() else {
                return dialog.on_ok(|_, _, _| false);
            };
            entity.read(cx).render_dialog(dialog, owner.clone(), revision, cx)
        });
        let focus_scope = window.focused(cx);
        if let Some(input) = &input {
            input.update(cx, |input, cx| input.focus(window, cx));
        }
        Self {
            revision,
            dialog_id,
            focus_scope,
            command,
            prepared: None,
            input,
            _subscription: None,
        }
    }
}

pub struct FileActions {
    form: Option<FileActionForm>,
    task: Option<Task<()>>,
    error: Option<String>,
    revision: u64,
    submitted: bool,
}

impl EventEmitter<FileActionEvent> for FileActions {}

impl FileActions {
    pub fn new(_: &mut Context<Self>) -> Self {
        Self { form: None, task: None, error: None, revision: 0, submitted: false }
    }

    pub fn is_busy(&self) -> bool {
        self.task.is_some()
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn execute(&mut self, command: FileCommand, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || self.form.is_some() || window.has_active_dialog(cx) {
            return;
        }
        self.revision = self.revision.wrapping_add(1);
        self.error = None;
        let revision = self.revision;
        let input = (!command.is_delete()).then(|| cx.new(|cx| InputState::new(window, cx)));
        if let (Some(input), FileCommand::Rename { path, .. }) = (&input, &command)
            && let Some(name) = path.file_name().and_then(|name| name.to_str())
        {
            input.update(cx, |input, cx| input.set_value(name, window, cx));
        }
        let mut form = FileActionForm::open(revision, command.clone(), input, window, cx);
        if let Some(input) = &form.input {
            form._subscription =
                Some(cx.subscribe_in(input, window, move |_, _, event, window, cx| {
                    let enter = match event {
                        InputEvent::PressEnter { .. } => true,
                        InputEvent::Change => false,
                        _ => return,
                    };
                    cx.defer_in(window, move |this, window, cx| {
                        let Some(input) = this
                            .form
                            .as_ref()
                            .filter(|form| form.revision == revision)
                            .and_then(|form| form.input.as_ref())
                        else {
                            return;
                        };
                        if enter {
                            if input.focus_handle(cx).is_focused(window) {
                                this.confirm(revision, window, cx);
                            }
                        } else if !this.is_busy() {
                            this.error = validate_basename(input.read(cx).value().as_str())
                                .err()
                                .map(|error| error.to_string());
                            window.refresh();
                            cx.notify();
                        }
                    });
                }));
        }
        self.form = Some(form);
        let task = cx.background_spawn(async move { PreparedAction::new(command) });
        self.task = Some(cx.spawn_in(window, async move |owner, cx| {
            let mut result = Some(task.await);
            let _ = owner.update_in(cx, |this, window, cx| {
                if let Some(result) = result.take() {
                    this.prepared(revision, result, cx);
                    window.refresh();
                }
            });
            if let Some(result) = result {
                let _ = owner.update(cx, |this, cx| {
                    if this.revision == revision {
                        this.prepared(revision, result, cx);
                        this.form = None;
                    }
                });
            }
        }));
        cx.notify();
    }

    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.dismiss_form(self.revision, window, cx) && !window.has_active_dialog(cx)
    }

    fn dismiss_form(&mut self, revision: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.submitted || self.revision != revision {
            return false;
        }
        let Some(form) = self.form.take() else {
            return !self.is_busy();
        };
        self.revision = self.revision.wrapping_add(1);
        self.task = None;
        self.error = None;
        window.close_dialog_by_id(form.dialog_id, cx);
        cx.notify();
        true
    }

    fn prepared(
        &mut self,
        revision: u64,
        result: Result<PreparedAction, FileActionError>,
        cx: &mut Context<Self>,
    ) {
        if self.revision != revision {
            return;
        }
        self.task = None;
        if let Some(form) = &mut self.form {
            match result {
                Ok(prepared) => {
                    form.command = prepared.command().clone();
                    form.prepared = Some(prepared);
                },
                Err(error) => self.error = Some(error.to_string()),
            }
        }
        cx.notify();
    }

    fn confirm(&mut self, revision: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_busy() || !window.has_active_dialog(cx) {
            return;
        }
        let Some(form) = self.form.as_ref().filter(|form| form.revision == revision) else {
            return;
        };
        if !form.focus_scope.as_ref().is_some_and(|scope| scope.contains_focused(window, cx)) {
            return;
        }
        let Some(prepared) = form.prepared.clone() else {
            return;
        };
        let dialog_id = form.dialog_id;
        let name = form.input.as_ref().map(|input| input.read(cx).value().to_string());
        if let Some(name) = &name
            && let Err(error) = validate_basename(name.as_str())
        {
            self.error = Some(error.to_string());
            window.refresh();
            cx.notify();
            return;
        }
        self.error = None;
        self.submitted = true;
        let task = cx.background_spawn(async move { prepared.execute(name.as_deref()) });
        self.task = Some(cx.spawn_in(window, async move |owner, cx| {
            let mut result = Some(task.await);
            let _ = owner.update_in(cx, |this, window, cx| {
                if let Some(result) = result.take() {
                    if this.finished(revision, result, cx) {
                        window.close_dialog_by_id(dialog_id, cx);
                    }
                    window.refresh();
                }
            });
            if let Some(result) = result {
                let _ = owner.update(cx, |this, cx| {
                    if this.revision == revision {
                        this.finished(revision, result, cx);
                        this.form = None;
                    }
                });
            }
        }));
        window.refresh();
        cx.notify();
    }

    fn finished(
        &mut self,
        revision: u64,
        result: Result<FileActionEvent, FileActionError>,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.revision != revision {
            return false;
        }
        self.task = None;
        self.submitted = false;
        let success = match result {
            Ok(event) => {
                self.form = None;
                cx.emit(event);
                true
            },
            Err(error) => {
                self.error = Some(error.to_string());
                #[cfg(any(target_os = "macos", target_os = "linux"))]
                if let FileActionError::PartialDelete { path, .. } = &error {
                    cx.emit(FileActionEvent::refresh(path.clone()));
                }
                false
            },
        };
        cx.notify();
        success
    }
}

fn display_name(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

fn validate_basename(name: impl AsRef<str>) -> Result<(), FileActionError> {
    let name = name.as_ref();
    if name.trim().is_empty() || matches!(name, "." | "..") {
        return Err(FileActionError::invalid_name(text::name_required()));
    }
    if name.contains(['/', '\\', '\0']) {
        return Err(FileActionError::invalid_name(text::name_separator()));
    }
    if name.eq_ignore_ascii_case(".git") {
        return Err(FileActionError::invalid_name(text::name_git()));
    }
    #[cfg(target_os = "macos")]
    if name.contains(':') {
        return Err(FileActionError::invalid_name(text::name_colon()));
    }
    #[cfg(windows)]
    {
        if name.contains(['<', '>', ':', '"', '|', '?', '*'])
            || name.chars().any(|ch| ch < ' ')
            || name.ends_with(['.', ' '])
        {
            return Err(FileActionError::invalid_name(text::name_windows_invalid()));
        }
        let stem = name.split('.').next().unwrap_or_default().trim_end().to_uppercase();
        let device = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
        if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$")
            || device.is_some_and(|number| {
                matches!(
                    number,
                    "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
        {
            return Err(FileActionError::invalid_name(text::name_windows_reserved()));
        }
    }
    Ok(())
}
