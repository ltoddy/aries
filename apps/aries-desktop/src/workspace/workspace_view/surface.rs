use gpui_kit::base::{ResizeHandleRenderer, ResizeHandleState};
use gpui_kit::component::{resize_handle_appearance, window_paddings};

use crate::workspace::workspace_view::*;

pub const SURFACE_GAP: Pixels = px(6.);
pub const SURFACE_HALF_GAP: Pixels = px(3.);
pub const TITLE_BAR_HEIGHT: Rems = rems(2.25);

const SURFACE_RADIUS: Pixels = px(10.);
const SURFACE_BORDER: Pixels = px(1.);
const SURFACE_PADDING: Pixels = SURFACE_HALF_GAP;

pub fn surface(p: Palette, background: Hsla) -> Div {
    div()
        .size_full()
        .min_w_0()
        .min_h_0()
        .rounded(SURFACE_RADIUS)
        .border(SURFACE_BORDER)
        .border_color(p.surface_border())
        .bg(background)
        .p(SURFACE_PADDING)
        .overflow_hidden()
}

pub fn surface_resize_handle() -> ResizeHandleRenderer {
    let appearance = resize_handle_appearance();
    Rc::new(move |handle, window, cx| {
        if handle.state() == ResizeHandleState::Idle {
            Some(div().into_any_element())
        } else {
            appearance(handle, window, cx)
        }
    })
}

pub fn workspace_size(window: &Window) -> Size<Pixels> {
    let viewport = window.viewport_size();
    let frame = window_paddings(window);
    let mut width = viewport.width - frame.left - frame.right;
    let mut height = viewport.height - frame.top - frame.bottom;
    if let Decorations::Client { tiling } = window.window_decorations() {
        let border = |tiled| if tiled { Pixels::ZERO } else { px(1.) };
        width -= border(tiling.left) + border(tiling.right);
        height -= border(tiling.top) + border(tiling.bottom);
    }
    size(width.max(Pixels::ZERO), height.max(Pixels::ZERO))
}

pub fn sidebar_width_range(width: Pixels, font: Pixels) -> Option<std::ops::Range<Pixels>> {
    let minimum = font * 13.75;
    let content_minimum = font * 26.;
    let maximum = (width - content_minimum - SURFACE_GAP * 3.).min(font * 30.);
    (maximum >= minimum).then_some(minimum..maximum)
}
