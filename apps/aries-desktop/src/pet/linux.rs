use gpui_kit::layer_shell::{Anchor, KeyboardInteractivity, Layer, LayerShellOptions};
use gpui_kit::{
    AnyWindowHandle, App, AsyncApp, Bounds, Entity, Pixels, Point, Size, Window, WindowBounds,
    WindowKind, WindowOptions, point, px,
};

use self::x11::Mover;
use crate::pet::PetError;
use crate::pet::position::{Desktop, Position};
use crate::pet::view::{
    OpenedWindow, PET_APP_ID, PetView, base_window_options, build_pet_window, open_popup,
};

mod x11;

#[derive(Default)]
pub struct Surface {
    display_uuid: Option<String>,
    input_regions: Vec<Bounds<Pixels>>,
    mover: Option<Mover>,
    x11_drag: Option<X11Drag>,
}

impl Surface {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn new(handle: AnyWindowHandle, desktop: Option<&Desktop>, cx: &mut App) -> Self {
        let mover = if desktop.is_none() {
            handle.update(cx, |_, window, _| Mover::new(window)).ok().flatten()
        } else {
            None
        };
        let display_uuid = desktop.map(|desktop| desktop.uuid().to_string());
        Self { display_uuid, mover, ..Self::default() }
    }

    pub fn is_anchored(&self) -> bool {
        self.display_uuid.is_some()
    }

    pub fn sprite_origin(
        &self,
        max: Point<Pixels>,
        position: &mut Option<Position>,
    ) -> Option<Point<Pixels>> {
        let display_uuid = self.display_uuid.as_ref()?;
        let origin = position.as_ref().map_or(max, |saved| point(px(saved.x()), px(saved.y())));
        let origin = point(origin.x.clamp(px(0.), max.x), origin.y.clamp(px(0.), max.y));
        let uuid = position.as_ref().map_or(display_uuid.as_str(), Position::display_uuid);
        *position = Some(Position::new(origin, uuid));
        Some(origin)
    }

    pub fn update_input_region(&mut self, window: &mut Window, regions: &[Bounds<Pixels>]) {
        if self.input_regions.as_slice() != regions {
            window.set_input_region(Some(regions));
            self.input_regions = regions.to_vec();
        }
    }

    pub fn press(&mut self, press: Point<Pixels>, position: Option<&Position>, window: &Window) {
        if let (Some(_), Some(position)) = (&self.mover, position) {
            let origin = window.window_bounds().get_bounds().origin;
            self.x11_drag = Some(X11Drag::new(origin, press, position.clone()));
        }
    }

    pub fn handles_drag(&self) -> bool {
        self.is_anchored() || self.x11_drag.is_some()
    }

    pub fn drag(
        &self,
        cursor: Point<Pixels>,
        press: &mut Point<Pixels>,
        position: &mut Option<Position>,
        cell: Size<Pixels>,
        window: &Window,
    ) -> Result<Option<Pixels>, PetError> {
        if let Some(drag) = &self.x11_drag {
            let delta = cursor - drag.press;
            let Some(mover) = &self.mover else {
                return Ok(None);
            };
            if delta.x == px(0.) && delta.y == px(0.) {
                return Ok(None);
            }
            mover.move_to(drag.origin + delta, window.scale_factor())?;
            let saved = &drag.position;
            *position = Some(Position::new(
                point(px(saved.x() + f32::from(delta.x)), px(saved.y() + f32::from(delta.y))),
                saved.display_uuid(),
            ));
            return Ok(Some(delta.x));
        }
        let delta = cursor - *press;
        if delta.x == px(0.) && delta.y == px(0.) {
            return Ok(None);
        }
        *press = cursor;
        let Some(saved) = position.as_ref() else {
            return Ok(None);
        };
        let surface = window.bounds().size;
        let max = point(
            (surface.width - cell.width).max(px(0.)),
            (surface.height - cell.height).max(px(0.)),
        );
        let origin = point(
            px(saved.x() + f32::from(delta.x)).clamp(px(0.), max.x),
            px(saved.y() + f32::from(delta.y)).clamp(px(0.), max.y),
        );
        *position = Some(Position::new(origin, saved.display_uuid()));
        Ok(Some(delta.x))
    }

    pub fn release(&mut self) -> bool {
        self.x11_drag = None;
        self.is_anchored() || self.mover.is_some()
    }
}

struct X11Drag {
    origin: Point<Pixels>,
    press: Point<Pixels>,
    position: Position,
}

impl X11Drag {
    fn new(origin: Point<Pixels>, press: Point<Pixels>, position: Position) -> Self {
        Self { origin, press, position }
    }
}

pub async fn open_pet_window(
    saved: Option<&Position>,
    content: &Entity<PetView>,
    cx: &AsyncApp,
) -> Result<OpenedWindow, PetError> {
    if cx.update(|cx| cx.compositor_name() == "Wayland") {
        let revision = content.read_with(cx, |this, _| this.open_revision());
        let desktop = cx.update(|cx| Position::desktop(saved, cx))?;
        let options = layer_shell_options(&desktop);
        match cx.open_window(options, build_pet_window(content.clone())).await {
            Ok(handle) => return Ok((AnyWindowHandle::from(handle), Some(desktop), None)),
            Err(error) if content.read_with(cx, |this, _| this.open_revision() != revision) => {
                return Err(PetError::window(error.to_string()));
            },
            Err(_) => {},
        }
    }
    open_popup(saved, content, cx).await
}

fn layer_shell_options(desktop: &Desktop) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(desktop.bounds())),
        display_id: Some(desktop.display_id()),
        kind: WindowKind::LayerShell(LayerShellOptions {
            namespace: PET_APP_ID.into(),
            layer: Layer::Top,
            anchor: Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT,
            exclusive_zone: Some(px(0.)),
            exclusive_edge: None,
            margin: None,
            keyboard_interactivity: KeyboardInteractivity::None,
        }),
        ..base_window_options()
    }
}
