use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::component::{ActiveTheme, Theme};
use gpui_kit::*;

use crate::pet::position::Position;
use crate::pet::sprites::{Clip, Sprites};
use crate::pet::view::{OpenedWindow, PetState, PetView};
use crate::pet::{PetError, Surface, configure, open_pet_window, show_main};
use crate::workspace::WorkspaceView;

impl PetView {
    fn new(
        workspace: &Entity<WorkspaceView>,
        main_window: AnyWindowHandle,
        position_file: impl Into<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Self {
        let position_file = position_file.into();
        let sessions = workspace.read(cx).pet_sessions(cx);
        let completions =
            sessions.iter().map(|session| (session.id(), session.completion())).collect();
        let usages = sessions.iter().map(|session| (session.id(), session.usage())).collect();
        let position = match Position::load(&position_file) {
            Ok(position) => position,
            Err(error) => {
                tracing::debug!(%error, "无法恢复宠物位置");
                None
            },
        };
        let scale = workspace.read(cx).preferences(cx).pet_scale();
        let font_size = cx.theme().font_size;
        let theme = cx.observe_global::<Theme>(|this, cx| this.apply_layout(this.scale, cx));
        let observation = cx.observe(workspace, |this, workspace, cx| {
            let scale = workspace.read(cx).preferences(cx).pet_scale();
            this.apply_layout(scale, cx);
            this.sync(workspace.read(cx).pet_sessions(cx), cx);
        });
        let weak = cx.weak_entity();
        let displays = cx.observe_displays(move |_, cx| {
            let weak = weak.clone();
            cx.defer(move |cx| {
                if let Some(view) = weak.upgrade() {
                    restore_display(&view, cx);
                }
            });
        });
        let weak = cx.weak_entity();
        let quit = App::on_app_quit(cx, move |cx| {
            let saved = weak.upgrade().and_then(|view| {
                view.update(cx, |this, _| {
                    this.open_revision = this.open_revision.wrapping_add(1);
                    this.timer = None;
                    this.sleep_task = None;
                    this.save_task = None;
                    this.position.clone().map(|position| (position, this.position_file.clone()))
                })
            });
            cx.background_spawn(async move {
                if let Some((position, position_file)) = saved
                    && let Err(error) = position.save(&position_file)
                {
                    tracing::debug!(%error, "无法保存宠物位置");
                }
            })
        });
        Self {
            workspace: workspace.downgrade(),
            main_window,
            window: None,
            open_revision: 0,
            sprites: None,
            sessions,
            completions,
            usages,
            today_usage: None,
            usage_task: None,
            pending_completion: None,
            target: None,
            clip: Clip::idle(),
            frame: 0,
            scale,
            font_size,
            transient: false,
            position,
            position_file,
            press: None,
            waiting_focus: cx.focus_handle().tab_stop(true),
            dragged: false,
            visible: false,
            surface: Surface::empty(),
            timer: None,
            sleep_task: None,
            save_task: None,
            _subscriptions: vec![observation, theme, displays, quit],
            window_subscriptions: Vec::new(),
        }
    }

    fn apply_layout(&mut self, scale: f32, cx: &mut Context<Self>) {
        let font_size = cx.theme().font_size;
        if self.scale == scale && self.font_size == font_size {
            return;
        }
        self.scale = scale;
        self.font_size = font_size;
        if self.sprites.is_none() {
            cx.notify();
            return;
        }
        let revision = self.open_revision;
        let view = cx.weak_entity();
        cx.defer(move |cx| {
            let Some(view) = view.upgrade() else {
                return;
            };
            if view.read(cx).open_revision != revision {
                return;
            }
            view.update(cx, |this, cx| this.hide(cx));
            if let Err(error) = show(&view, cx) {
                view.update(cx, |this, cx| this.hide(cx));
                PetView::report(error);
            }
        });
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        self.open_revision = self.open_revision.wrapping_add(1);
        self.timer = None;
        self.sleep_task = None;
        self.usage_task = None;
        self.visible = false;
        self.press = None;
        self.transient = false;
        self.pending_completion = None;
        self.window_subscriptions.clear();
        self.surface = Surface::empty();
        self.sprites = None;
        if let Some(handle) = self.window.take() {
            cx.defer(move |cx| {
                if let Err(error) = handle.update(cx, |_, window, _| window.remove_window()) {
                    PetView::report(PetError::window(error.to_string()));
                }
            });
        }
        cx.notify();
    }

    fn remember_position(&mut self, position: Position, cx: &mut Context<Self>) {
        if self.position.as_ref() == Some(&position) {
            return;
        }
        self.position = Some(position);
        self.persist_position(cx);
    }

    fn persist_position(&mut self, cx: &mut Context<Self>) {
        let Some(position) = self.position.clone() else {
            return;
        };
        let position_file = self.position_file.clone();
        self.save_task = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(300)).await;
            let result = cx.background_spawn(async move { position.save(&position_file) }).await;
            if let Err(error) = result {
                tracing::debug!(%error, "无法保存宠物位置");
            }
        }));
    }
}

pub fn save_released_position(view: &mut PetView, window: &Window, cx: &mut Context<PetView>) {
    if view.surface.release() {
        view.persist_position(cx);
    } else {
        match Position::from_window(window, cx) {
            Ok(position) => view.remember_position(position, cx),
            Err(error) => PetView::report(error),
        }
    }
}

fn show(view: &Entity<PetView>, cx: &mut App) -> Result<(), PetError> {
    if view.read(cx).sprites.is_some() {
        return Ok(());
    }
    let sprites = Sprites::load()?;
    let saved = view.read(cx).position.clone();
    let revision = view.update(cx, |this, cx| {
        this.sprites = Some(sprites);
        this.transient = false;
        this.pending_completion = None;
        this.clip = Clip::idle();
        this.frame = 0;
        this.schedule_sleep(cx);
        cx.notify();
        this.open_revision
    });
    let content = view.clone();
    cx.spawn(async move |cx| {
        if content.read_with(cx, |this, _| this.open_revision != revision) {
            return;
        }
        let opened = open_pet_window(saved.as_ref(), &content, cx).await;
        cx.update(|cx| {
            if content.read(cx).open_revision != revision {
                if let Ok((handle, _, _)) = opened {
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                }
                return;
            }
            if let Err(error) = opened.and_then(|opened| finish_open(&content, saved, opened, cx)) {
                content.update(cx, |this, cx| this.hide(cx));
                PetView::report(error);
            }
        });
    })
    .detach();
    Ok(())
}

fn finish_open(
    view: &Entity<PetView>,
    saved: Option<Position>,
    (handle, desktop, placement): OpenedWindow,
    cx: &mut App,
) -> Result<(), PetError> {
    let surface = Surface::new(handle, desktop.as_ref(), cx);
    let position = match (&desktop, &placement) {
        (Some(_), _) => saved,
        (None, Some(placement)) => Some(placement.position().clone()),
        (None, None) => return Err(PetError::window("无法确定宠物窗口位置".into())),
    };
    view.update(cx, |this, _| {
        this.window = Some(handle);
        this.surface = surface;
        this.visible = false;
        this.position = position;
    });
    let close_weak = view.downgrade();
    let visibility_weak = view.downgrade();
    let display_weak = view.downgrade();
    let entity = view.clone();
    let (subscriptions, initial_visibility) = handle
        .update(cx, |_, window, cx| {
            configure(window)?;
            window.on_window_should_close(cx, move |_, cx| {
                let weak = close_weak.clone();
                cx.defer(move |cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if this.window == Some(handle) {
                            this.hide(cx);
                        }
                    });
                });
                false
            });
            let visibility = window.observe_window_visibility(move |visibility, _, cx| {
                let weak = visibility_weak.clone();
                cx.defer(move |cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if this.window == Some(handle) {
                            this.visible = visibility.is_visible();
                            if !this.visible {
                                this.pending_completion = None;
                            }
                            this.start_timer(cx);
                        }
                    });
                });
            });
            let bounds = entity.update(cx, |_, cx| {
                cx.observe_window_bounds(window, move |this, window, cx| {
                    if this.window == Some(handle) && !this.surface.is_anchored() {
                        match Position::from_window(window, cx) {
                            Ok(position) => this.remember_position(position, cx),
                            Err(error) => PetView::report(error),
                        }
                    }
                })
            });
            let display = window.observe_window_display(move |window, cx| {
                let position = Position::from_window(window, cx);
                let weak = display_weak.clone();
                cx.defer(move |cx| {
                    let _ = weak.update(cx, |this, cx| {
                        if this.window == Some(handle) && !this.surface.is_anchored() {
                            match position {
                                Ok(position) => this.remember_position(position, cx),
                                Err(error) => PetView::report(error),
                            }
                        }
                    });
                });
            });
            Ok::<_, PetError>((vec![visibility, bounds, display], window.visibility()))
        })
        .map_err(|error| PetError::window(error.to_string()))??;
    view.update(cx, |this, cx| {
        this.window_subscriptions = subscriptions;
        this.visible = initial_visibility.is_visible();
        if let Some(workspace) = this.workspace.upgrade() {
            let sessions = workspace.read(cx).pet_sessions(cx);
            this.completions =
                sessions.iter().map(|session| (session.id(), session.completion())).collect();
            this.usages = sessions.iter().map(|session| (session.id(), session.usage())).collect();
            this.sync(sessions, cx);
        }
        this.refresh_usage(Duration::ZERO, cx);
        this.start_timer(cx);
        cx.notify();
    });
    Ok(())
}

fn restore_display(view: &Entity<PetView>, cx: &mut App) {
    if view.read(cx).window.is_none() && view.read(cx).sprites.is_some() {
        view.update(cx, |this, cx| this.hide(cx));
        if let Err(error) = show(view, cx) {
            PetView::report(error);
        }
        return;
    }
    if view.read(cx).window.is_none() || view.read(cx).surface.is_anchored() {
        return;
    }
    match Position::bounds(view.read(cx).position.as_ref(), view.read(cx).scale, cx) {
        Ok(placement) if Some(placement.position()) != view.read(cx).position.as_ref() => {
            view.update(cx, |this, cx| {
                this.hide(cx);
                this.position = Some(placement.position().clone());
            });
            if let Err(error) = show(view, cx) {
                view.update(cx, |this, cx| this.hide(cx));
                PetView::report(error);
            }
        },
        Err(error) => {
            view.update(cx, |this, cx| this.hide(cx));
            PetView::report(error);
        },
        _ => {},
    }
}

pub fn init(
    workspace: &Entity<WorkspaceView>,
    main_window: AnyWindowHandle,
    position_file: impl Into<PathBuf>,
    cx: &mut App,
) {
    if cx.has_global::<PetState>() {
        return;
    }
    let visible = workspace.read(cx).preferences(cx).pet_visible();
    let view = cx.new(|cx| PetView::new(workspace, main_window, position_file, cx));
    cx.set_global(PetState::new(view.clone()));
    if !visible {
        return;
    }
    if let Err(error) = show(&view, cx) {
        view.update(cx, |this, cx| this.hide(cx));
        PetView::report(error);
    }
}

#[cfg(target_os = "macos")]
pub fn is_available(cx: &App) -> bool {
    cx.try_global::<PetState>().is_some_and(|state| {
        let view = state.view.read(cx);
        view.window.is_some() && view.visible
    })
}

pub fn set_visible(visible: bool, cx: &mut App) {
    cx.defer(move |cx| apply_visibility(visible, cx));
}

fn apply_visibility(visible: bool, cx: &mut App) {
    let Some(view) = cx.try_global::<PetState>().map(|state| state.view.clone()) else {
        return;
    };
    if view.read(cx).sprites.is_some() == visible {
        return;
    }
    if visible {
        if let Err(error) = show(&view, cx) {
            view.update(cx, |this, cx| this.hide(cx));
            PetView::report(error);
        }
        return;
    }
    let main_window = view.read(cx).main_window;
    if let Err(error) = main_window.update(cx, |_, window, _| show_main(window)) {
        PetView::report(PetError::window(error.to_string()));
    }
    cx.activate(true);
    view.update(cx, |this, cx| this.hide(cx));
}
