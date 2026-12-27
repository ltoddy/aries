use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::component::{ActiveTheme, Sizable};
use gpui_kit::*;

use crate::i18n::session as text;
use crate::pet::PetActivity;
use crate::pet::position::Position;
use crate::pet::sprites::Clip;
use crate::pet::status_card::PetStatusCard;
use crate::pet::view::window::save_released_position;
use crate::pet::view::{PetView, open_session, open_workspace};
use crate::{OpenWorkspace, Quit};

impl PetView {
    fn origin(&mut self, surface: Size<Pixels>, cell: Size<Pixels>) -> Point<Pixels> {
        let max = point(
            (surface.width - cell.width).max(px(0.)),
            (surface.height - cell.height).max(px(0.)),
        );
        self.surface
            .sprite_origin(max, &mut self.position)
            .unwrap_or_else(|| point(max.x / 2., max.y))
    }

    fn press(&mut self, event: &MouseDownEvent, window: &Window, cx: &mut Context<Self>) {
        if window.default_prevented() {
            return;
        }
        gpui_kit::base::GlobalState::suppress_text_selection(cx);
        self.press = Some(event.position);
        self.dragged = false;
        self.surface.press(event.position, self.position.as_ref(), window);
    }

    fn move_pointer(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(press) = self.press else {
            return;
        };
        if self.surface.handles_drag() {
            self.drag(event, window, cx);
            return;
        }
        if event.dragging() && !self.dragged {
            let delta = event.position - press;
            if f32::from(delta.x).abs() + f32::from(delta.y).abs() >= 4. {
                self.dragged = true;
                gpui_kit::base::TextSelection::end(window, cx);
                cx.stop_active_drag(window);
                window.start_window_move();
            }
        }
    }

    fn drag(&mut self, event: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        if !event.dragging() {
            return;
        }
        let Some(press) = &mut self.press else {
            return;
        };
        match self.surface.drag(
            event.position,
            press,
            &mut self.position,
            Position::cell(self.scale),
            window,
        ) {
            Ok(Some(delta)) => {
                self.dragged = true;
                self.run(delta, cx);
                if self.surface.is_anchored() {
                    cx.notify();
                }
            },
            Ok(None) => {},
            Err(error) => PetView::report(error),
        }
    }

    fn run(&mut self, delta: Pixels, cx: &mut Context<Self>) {
        if delta > px(0.) {
            self.set_clip(Clip::run_right(), false, cx);
        } else if delta < px(0.) {
            self.set_clip(Clip::run_left(), false, cx);
        }
    }

    fn release(&mut self, window: &Window, cx: &mut Context<Self>) {
        let clicked = self.press.take().is_some() && !self.dragged;
        if std::mem::take(&mut self.dragged) {
            self.settle(cx);
        }
        save_released_position(self, window, cx);
        if clicked {
            if self.busy_session().is_none() {
                self.set_clip(Clip::waving(), true, cx);
            }
            cx.defer(open_workspace);
        }
    }

    fn render_status(
        &self,
        region: Bounds<Pixels>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<Anchored> {
        let waiting =
            self.busy_session().filter(|session| session.activity() == PetActivity::Waiting);
        if self.today_usage.is_none() && waiting.is_none() {
            return None;
        }
        let gap = rems(0.25).to_pixels(window.rem_size());
        let waiting = waiting.map(|session| {
            let id = session.id();
            Button::new(("pet-waiting", id))
                .ghost()
                .small()
                .w_full()
                .label(text::waiting())
                .accessibility_label(text::open_waiting_session())
                .track_focus(&self.waiting_focus)
                .on_click(move |_, _, cx| open_session(Some(id), cx))
        });
        let mut card =
            PetStatusCard::new(window.bounds().size.width - gap * 2., self.today_usage, waiting);
        if self.surface.is_anchored() {
            let entity = cx.entity();
            card = card.with_overlay(
                canvas(
                    move |bounds, window, cx| {
                        entity.update(cx, |this, _| {
                            this.surface.update_input_region(window, &[region, bounds]);
                        });
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            );
        }
        Some(
            anchored()
                .anchor(Anchor::BottomCenter)
                .attach(region, Anchor::TopCenter)
                .offset(point(px(0.), -gap))
                .child(card),
        )
    }
}

impl Render for PetView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.window != Some(window.window_handle()) {
            return div();
        }
        let frame = if cx.reduce_motion() { 0 } else { self.frame };
        let sprite = self.sprites.as_ref().map(|sprites| sprites.frame(self.clip, frame));
        let cell = Position::cell(self.scale);
        window.set_rem_size(cx.theme().font_size);
        let origin = self.origin(window.bounds().size, cell);
        let region = Bounds::new(origin, cell);
        let status = self.render_status(region, window, cx);
        if self.surface.is_anchored() && status.is_none() {
            self.surface.update_input_region(window, &[region]);
        }
        div()
            .size_full()
            .relative()
            .font_family(cx.theme().font_family.clone())
            .text_color(cx.theme().foreground)
            .on_mouse_move(
                cx.listener(|this, event, window, cx| this.move_pointer(event, window, cx)),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, window, cx| this.release(window, cx)),
            )
            .child(
                div()
                    .id("aries-pet")
                    .absolute()
                    .left(origin.x)
                    .top(origin.y)
                    .w(cell.width)
                    .h(cell.height)
                    .aria_label(match self.clip {
                        clip if clip == Clip::waiting() => text::pet_waiting(),
                        clip if clip == Clip::running() => text::pet_working(),
                        clip if clip == Clip::jumping() => text::pet_finished(),
                        clip if clip == Clip::failed() => text::pet_failed(),
                        clip if clip == Clip::run_right() => text::pet_run_right(),
                        clip if clip == Clip::run_left() => text::pet_run_left(),
                        clip if clip == Clip::sleep() => text::pet_sleeping(),
                        _ => text::pet_action(),
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, event: &MouseDownEvent, window, cx| {
                            this.press(event, window, cx)
                        }),
                    )
                    .children(sprite.map(|sprite| img(sprite).size_full()))
                    .context_menu(|menu, _, _| {
                        menu.menu(text::open_workspace(), Box::new(OpenWorkspace))
                            .separator()
                            .menu(text::quit(), Box::new(Quit))
                    }),
            )
            .children(status)
    }
}
