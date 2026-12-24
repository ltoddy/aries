mod input;
mod paint;
mod session;
mod status;

use std::path::PathBuf;

use alacritty_terminal::grid::{Dimensions as _, Scroll};
use alacritty_terminal::index::Line;
use alacritty_terminal::term::TermMode;
use alacritty_terminal::vte::ansi::{ClearMode, Handler};
use gpui_kit::base::GlobalState;
use gpui_kit::component::ActiveTheme;
use gpui_kit::prelude::*;
use gpui_kit::{
    App, Bounds, Context, Entity, FocusHandle, Focusable, Keystroke, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Subscription, Task, Window, canvas, div, px,
};

gpui_kit::actions!(terminal, [ClearTerminal, CopyTerminal, PasteTerminal]);

pub use self::session::Status;
use self::session::{Dimensions, GridSize, Session, StartError, WriteError};
use crate::i18n::tools as text;
use crate::workspace::settings::typography;

#[derive(Clone, Copy)]
struct PaintedGrid {
    bounds: Bounds<Pixels>,
    size: GridSize,
    resize_revision: u64,
    display_offset: usize,
}

impl PaintedGrid {
    fn new(
        bounds: Bounds<Pixels>,
        size: GridSize,
        resize_revision: u64,
        display_offset: usize,
    ) -> Self {
        Self { bounds, size, resize_revision, display_offset }
    }
}

pub struct TerminalView {
    directory: PathBuf,
    focus_handle: FocusHandle,
    session: Option<Session>,
    status: Status,
    notifications: async_channel::Sender<()>,
    _task: Task<()>,
    _quit_subscription: Subscription,
    _keystroke_subscription: Subscription,
    measured_grid: GridSize,
    painted_grid: Option<PaintedGrid>,
    cursor_bounds: Option<Bounds<Pixels>>,
    preedit: String,
    preedit_selection: std::ops::Range<usize>,
    input_error: Option<String>,
    scroll_remainder: f32,
    selecting: bool,
    visible: bool,
}

impl TerminalView {
    pub fn open(directory: impl Into<PathBuf>, cx: &mut App) -> Option<Entity<Self>> {
        self::session::AVAILABLE.then(|| cx.new(|cx| Self::new(directory.into(), cx)))
    }

    fn new(directory: PathBuf, cx: &mut Context<Self>) -> Self {
        let (notifications, receiver) = async_channel::bounded(1);
        let task = cx.spawn(async move |this, cx| {
            while receiver.recv().await.is_ok() {
                if this
                    .update(cx, |this, cx| {
                        if let Some(session) = &this.session {
                            this.status = session.status();
                        }
                        if this.visible {
                            cx.notify();
                        }
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor().timer(std::time::Duration::from_millis(16)).await;
            }
        });
        let quit_subscription = cx.on_app_quit(|this, _| {
            let session = this.session.take();
            async move {
                if let Some(session) = session {
                    session.shutdown().await;
                }
            }
        });
        let entity = cx.weak_entity();
        let keystroke_subscription = cx.intercept_keystrokes(move |event, window, cx| {
            let Some(entity) = entity.upgrade() else {
                return;
            };
            if entity.read(cx).focus_handle.is_focused(window) {
                entity.update(cx, |this, cx| this.key_down(&event.keystroke, cx));
            }
        });
        let mut view = Self {
            directory,
            focus_handle: cx.focus_handle().tab_stop(true),
            session: None,
            status: Status::starting(),
            notifications,
            _task: task,
            _quit_subscription: quit_subscription,
            _keystroke_subscription: keystroke_subscription,
            measured_grid: GridSize::new(Dimensions::new(80, 24), 8., 18., 18. / 1.4),
            painted_grid: None,
            cursor_bounds: None,
            preedit: String::new(),
            preedit_selection: 0..0,
            input_error: None,
            scroll_remainder: 0.,
            selecting: false,
            visible: true,
        };
        let _ = view.start();
        view
    }

    pub fn status(&self) -> Status {
        self.session.as_ref().map_or_else(|| self.status.clone(), Session::status)
    }

    pub fn set_visible(&mut self, visible: bool, cx: &mut Context<Self>) {
        if self.visible != visible {
            self.visible = visible;
            if !visible {
                self.selecting = false;
            }
            if visible {
                cx.notify();
            }
        }
    }

    pub fn directory(&self) -> &std::path::Path {
        &self.directory
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if let Some(session) = self.session.take() {
            cx.background_spawn(async move { session.shutdown().await }).detach();
        }
    }

    pub fn restart(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.session.take();
        self.painted_grid = None;
        self.cursor_bounds = None;
        self.preedit.clear();
        self.preedit_selection = 0..0;
        self.input_error = None;
        self.scroll_remainder = 0.;
        self.selecting = false;
        if let Err(error) = self.start() {
            crate::error::report(text::restart_failed().into(), &error, window, cx);
        }
        window.focus(&self.focus_handle, cx);
        window.notify_text_input_changed(&self.focus_handle);
        cx.notify();
    }

    fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = &self.session else {
            return;
        };
        let mut screen = match session.screen() {
            Ok(screen) => screen,
            Err(error) => {
                crate::error::report(text::clear_failed().into(), &error, window, cx);
                return;
            },
        };
        let terminal = screen.terminal_mut();
        terminal.scroll_display(Scroll::Bottom);
        if !terminal.mode().contains(TermMode::ALT_SCREEN) {
            let lines = terminal.screen_lines();
            let grid = terminal.grid_mut();
            let cursor_line = grid.cursor.point.line.0 as usize;
            grid.scroll_up(&(Line(0)..Line(lines as i32)), cursor_line);
            if lines > 1 {
                grid.reset_region(Line(1)..);
            }
            grid.cursor.point.line = Line(0);
            terminal.vi_mode_cursor.point = terminal.grid().cursor.point;
        }
        terminal.clear_screen(ClearMode::Saved);
        terminal.selection = None;
        self.selecting = false;
        self.scroll_remainder = 0.;
        cx.notify();
    }

    pub fn paste(&mut self, text: impl AsRef<str>, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.as_ref();
        if let Err(error) = self.paste_text(text, cx) {
            crate::error::report(text::paste_failed().into(), &error, window, cx);
        }
    }

    fn paste_text(
        &mut self,
        text: impl AsRef<str>,
        cx: &mut Context<Self>,
    ) -> Result<(), WriteError> {
        let text = text.as_ref();
        let session = self.session.as_ref().ok_or_else(WriteError::not_running)?;
        let bracketed = session
            .screen()
            .map_err(WriteError::from)?
            .terminal()
            .mode()
            .contains(TermMode::BRACKETED_PASTE);
        let text = text.replace('\0', "");
        let bytes = if bracketed {
            format!("\x1b[200~{}\x1b[201~", text.replace('\x1b', "")).into_bytes()
        } else {
            text.replace("\r\n", "\r").replace('\n', "\r").into_bytes()
        };
        self.send(bytes, cx)
    }

    fn start(&mut self) -> Result<(), StartError> {
        self.status = Status::starting();
        match Session::start(&self.directory, self.measured_grid, self.notifications.clone()) {
            Ok(session) => {
                self.session = Some(session);
                Ok(())
            },
            Err(error) => {
                self.status = Status::failed(&error);
                Err(error)
            },
        }
    }

    fn send(&mut self, bytes: Vec<u8>, cx: &mut Context<Self>) -> Result<(), WriteError> {
        if bytes.is_empty() {
            return Ok(());
        }
        let result = (|| {
            let session = self.session.as_ref().ok_or_else(WriteError::not_running)?;
            session.write(bytes)?;
            let mut screen = session.screen().map_err(WriteError::from)?;
            let terminal = screen.terminal_mut();
            terminal.selection = None;
            terminal.scroll_display(Scroll::Bottom);
            self.selecting = false;
            Ok(())
        })();
        self.input_error = result.as_ref().err().map(ToString::to_string);
        cx.notify();
        result
    }

    fn key_down(&mut self, key: &Keystroke, cx: &mut Context<Self>) {
        if key.modifiers.platform || key.is_modifier_key() || !self.preedit.is_empty() {
            return;
        }
        let mode = self
            .session
            .as_ref()
            .and_then(|session| session.screen().ok().map(|screen| *screen.terminal().mode()))
            .unwrap_or(TermMode::empty());
        if let Some(bytes) = self::input::key_bytes(key, mode) {
            let _ = self.send(bytes, cx);
            cx.stop_propagation();
        }
    }

    fn measure(&mut self, bounds: Bounds<Pixels>, window: &Window, cx: &App) {
        let font_size = typography::code_size_in_window(window);
        let cell_width = self::paint::cell_width(window, font_size, cx);
        let cell_height = font_size * 1.4;
        let dimensions = Dimensions::new(
            ((bounds.size.width / cell_width).floor() as usize).clamp(2, 1000),
            ((bounds.size.height / cell_height).floor() as usize).clamp(1, 1000),
        );
        let measured = GridSize::new(
            dimensions,
            f32::from(cell_width),
            f32::from(cell_height),
            f32::from(font_size),
        );
        if self.measured_grid != measured {
            self.measured_grid = measured;
            if let Some(session) = &self.session
                && let Err(error) = session.resize(measured)
            {
                self.input_error = Some(error.to_string());
            }
        }
    }
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for TerminalView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let paint_entity = entity.clone();
        let status = self::status::render(
            self.status(),
            self.input_error.as_deref(),
            cx.listener(|this, _, window, cx| this.restart(window, cx)),
        );
        div()
            .id("terminal-view")
            .key_context("Terminal")
            .track_focus(&self.focus_handle)
            .size_full()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_hidden()
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &ClearTerminal, window, cx| {
                this.clear(window, cx);
            }))
            .on_action(cx.listener(|this, _: &CopyTerminal, window, cx| {
                this.copy_selection(window, cx);
            }))
            .on_action(cx.listener(|this, _: &PasteTerminal, window, cx| {
                if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                    this.paste(&text, window, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    GlobalState::suppress_text_selection(cx);
                    window.focus(&this.focus_handle, cx);
                    this.start_selection(event, cx);
                }),
            )
            .on_scroll(cx.listener(|this, event: &gpui_kit::ScrollEvent, _, cx| {
                if event.modifiers.platform {
                    return;
                }
                let Some(painted) = this.painted_grid else {
                    return;
                };
                let cell_height = px(painted.size.cell_height());
                let delta = event.delta.pixel_delta(cell_height).y / cell_height;
                this.scroll_remainder += delta;
                let lines = this.scroll_remainder.trunc() as i32;
                this.scroll_remainder -= lines as f32;
                if lines != 0 {
                    if let Some(session) = &this.session
                        && let Ok(mut screen) = session.screen()
                    {
                        screen.terminal_mut().scroll_display(Scroll::Delta(lines));
                    }
                    cx.notify();
                }
                cx.stop_propagation();
            }))
            .children(status)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        entity.update(cx, |this, cx| this.measure(bounds, window, cx));
                    },
                    move |bounds, _, window, cx| {
                        paint_entity
                            .update(cx, |this, cx| self::paint::paint(this, bounds, window, cx));
                        let handle = paint_entity.read(cx).focus_handle.clone();
                        let mouse_entity = paint_entity.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                            if phase.bubble() {
                                mouse_entity.update(cx, |this, cx| {
                                    if this.selecting {
                                        if event.dragging() {
                                            this.update_selection(event.position, cx);
                                        } else {
                                            this.selecting = false;
                                        }
                                    }
                                });
                            }
                        });
                        let mouse_entity = paint_entity.clone();
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase.bubble() && event.button == MouseButton::Left {
                                mouse_entity.update(cx, |this, cx| {
                                    if this.selecting {
                                        this.update_selection(event.position, cx);
                                        this.selecting = false;
                                    }
                                });
                            }
                        });
                        window.handle_input(
                            &handle,
                            gpui_kit::ElementInputHandler::new(bounds, paint_entity),
                            cx,
                        );
                    },
                )
                .flex_1()
                .w_full()
                .min_h_0(),
            )
    }
}
