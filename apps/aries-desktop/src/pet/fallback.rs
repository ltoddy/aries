use gpui_kit::{AnyWindowHandle, App, Bounds, Pixels, Point, Size, Window};

use crate::pet::PetError;
use crate::pet::position::{Desktop, Position};

pub struct Surface;

impl Surface {
    pub fn empty() -> Self {
        Self
    }

    pub fn new(_: AnyWindowHandle, _: Option<&Desktop>, _: &mut App) -> Self {
        Self::empty()
    }

    pub fn is_anchored(&self) -> bool {
        false
    }

    pub fn sprite_origin(
        &self,
        _: Point<Pixels>,
        _: &mut Option<Position>,
    ) -> Option<Point<Pixels>> {
        None
    }

    pub fn update_input_region(&mut self, _: &mut Window, _: &[Bounds<Pixels>]) {}

    pub fn press(&mut self, _: Point<Pixels>, _: Option<&Position>, _: &Window) {}

    pub fn handles_drag(&self) -> bool {
        false
    }

    pub fn drag(
        &self,
        _: Point<Pixels>,
        _: &mut Point<Pixels>,
        _: &mut Option<Position>,
        _: Size<Pixels>,
        _: &Window,
    ) -> Result<Option<Pixels>, PetError> {
        Ok(None)
    }

    pub fn release(&mut self) -> bool {
        false
    }
}
