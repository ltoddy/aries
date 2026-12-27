mod animation;
mod presentation;
mod window;

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use gpui_kit::*;

#[cfg(target_os = "macos")]
pub use self::window::is_available;
pub use self::window::{init, set_visible};
use crate::ipc::Ipc;
use crate::pet::position::{Desktop, Placement, Position};
use crate::pet::sprites::{Clip, Sprites};
use crate::pet::{PetError, PetSession, Surface, configure_on_create, show_main};
use crate::workspace::WorkspaceView;

const USAGE_DEBOUNCE: Duration = Duration::from_millis(100);

struct PetState {
    view: Entity<PetView>,
}

impl PetState {
    fn new(view: Entity<PetView>) -> Self {
        Self { view }
    }
}

impl Global for PetState {}

pub struct PetView {
    workspace: WeakEntity<WorkspaceView>,
    main_window: AnyWindowHandle,
    window: Option<AnyWindowHandle>,
    open_revision: u64,
    sprites: Option<Sprites>,
    sessions: Vec<PetSession>,
    completions: HashMap<EntityId, u64>,
    usages: HashMap<EntityId, u64>,
    today_usage: Option<u64>,
    usage_task: Option<Task<()>>,
    pending_completion: Option<PetSession>,
    target: Option<EntityId>,
    clip: Clip,
    frame: usize,
    scale: f32,
    font_size: Pixels,
    transient: bool,
    position: Option<Position>,
    position_file: PathBuf,
    press: Option<Point<Pixels>>,
    waiting_focus: FocusHandle,
    dragged: bool,
    visible: bool,
    surface: Surface,
    timer: Option<Task<()>>,
    sleep_task: Option<Task<()>>,
    save_task: Option<Task<()>>,
    _subscriptions: Vec<Subscription>,
    window_subscriptions: Vec<Subscription>,
}

impl std::fmt::Debug for PetView {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PetView")
            .field("window", &self.window)
            .field("target", &self.target)
            .field("clip", &self.clip)
            .field("frame", &self.frame)
            .finish_non_exhaustive()
    }
}

impl PetView {
    #[cfg(target_os = "linux")]
    pub fn open_revision(&self) -> u64 {
        self.open_revision
    }

    fn sync_usage(&mut self, sessions: &[PetSession], cx: &mut Context<Self>) {
        let usage_changed = sessions.iter().any(|session| {
            self.usages.get(&session.id()).is_some_and(|usage| session.usage() > *usage)
        });
        self.usages = sessions.iter().map(|session| (session.id(), session.usage())).collect();
        if usage_changed && self.window.is_some() {
            self.refresh_usage(USAGE_DEBOUNCE, cx);
        }
    }

    fn refresh_usage(&mut self, delay: Duration, cx: &mut Context<Self>) {
        let client = cx.global::<Ipc>().client();
        self.usage_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(delay).await;
            let result = cx.background_spawn(async move { client.get_today_token_usage() }).await;
            let usage = match result {
                Ok(response) => response.token_usage.unwrap_or_default(),
                Err(error) => {
                    tracing::debug!(%error, "无法读取当日用量");
                    let _ = this.update(cx, |this, cx| {
                        this.today_usage = None;
                        cx.notify();
                    });
                    return;
                },
            };
            let total = if usage.total_tokens > 0 {
                usage.total_tokens
            } else {
                usage.input_tokens.saturating_add(usage.output_tokens)
            };
            let _ = this.update(cx, |this, cx| {
                this.today_usage = Some(total);
                cx.notify();
            });
        }));
    }

    fn dragging(&self) -> bool {
        self.press.is_some() && self.dragged
    }

    fn report(error: PetError) {
        tracing::debug!(%error, "宠物不可用");
    }
}

pub const PET_APP_ID: &str = "aries-pet";

pub type OpenedWindow = (AnyWindowHandle, Option<Desktop>, Option<Placement>);

pub async fn open_popup(
    saved: Option<&Position>,
    content: &Entity<PetView>,
    cx: &AsyncApp,
) -> Result<OpenedWindow, PetError> {
    let scale = content.read_with(cx, |this, _| this.scale);
    let placement = cx.update(|cx| Position::bounds(saved, scale, cx))?;
    let handle = cx
        .open_window(window_options(&placement, scale), build_pet_window(content.clone()))
        .await
        .map(AnyWindowHandle::from)
        .map_err(|error| PetError::window(error.to_string()))?;
    Ok((handle, None, Some(placement)))
}

pub fn build_pet_window(
    content: Entity<PetView>,
) -> impl FnOnce(&mut Window, &mut App) -> Entity<PetView> {
    move |window, _| {
        configure_on_create(window);
        content
    }
}

pub fn base_window_options() -> WindowOptions {
    WindowOptions {
        titlebar: None,
        focus: false,
        is_resizable: false,
        is_minimizable: false,
        app_owns_titlebar_drag: true,
        app_id: Some(PET_APP_ID.into()),
        window_background: WindowBackgroundAppearance::Transparent,
        ..WindowOptions::default()
    }
}

fn window_options(placement: &Placement, scale: f32) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(placement.bounds())),
        display_id: Some(placement.display_id()),
        kind: WindowKind::PopUp,
        window_min_size: Some(Position::cell(scale)),
        ..base_window_options()
    }
}

pub fn open_workspace(cx: &mut App) {
    let target = cx.try_global::<PetState>().and_then(|state| state.view.read(cx).target);
    open_session(target, cx);
}

fn open_session(target: Option<EntityId>, cx: &mut App) {
    let Some((workspace, window)) = cx.try_global::<PetState>().map(|state| {
        let pet = state.view.read(cx);
        (pet.workspace.clone(), pet.main_window)
    }) else {
        return;
    };
    cx.defer(move |cx| {
        cx.activate(true);
        let result = window
            .update(cx, |_, window, cx| {
                show_main(window);
                if let Some(id) = target {
                    workspace
                        .update(cx, |workspace, cx| workspace.focus_pet_session(id, window, cx))
                        .map_err(|error| PetError::window(error.to_string()))?;
                }
                Ok(())
            })
            .map_err(|error| PetError::window(error.to_string()))
            .and_then(|result| result);
        if let Err(error) = result {
            PetView::report(error);
        }
    });
}
