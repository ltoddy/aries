use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::i18n::conversation as text;
use crate::workspace::conversation::ClickHandler;
use crate::workspace::conversation::text::DisclosureChevron;
use crate::workspace::settings::palette::Palette;

#[derive(IntoElement)]
pub struct TurnSummary {
    turn: usize,
    live: bool,
    expanded: bool,
    failures: usize,
    palette: Palette,
    on_toggle: ClickHandler,
}

impl TurnSummary {
    pub fn new(
        turn: usize,
        live: bool,
        expanded: bool,
        failures: usize,
        palette: Palette,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { turn, live, expanded, failures, palette, on_toggle: Box::new(on_toggle) }
    }
}

impl RenderOnce for TurnSummary {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { turn, live, expanded, failures, palette: p, on_toggle } = self;
        let color = if !live && failures > 0 { p.danger() } else { p.muted() };
        let label = if live {
            text::working().to_owned()
        } else if failures > 0 {
            text::work_failures(failures)
        } else {
            text::work_finished().to_owned()
        };
        div()
            .w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                Button::new(("turn-summary", turn))
                    .ghost()
                    .xsmall()
                    .w_full()
                    .h_6()
                    .px_0()
                    .text_color(color)
                    .accessibility_label(if expanded {
                        text::collapse_steps()
                    } else {
                        text::expand_steps()
                    })
                    .on_click(on_toggle)
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xs()
                            .text_left()
                            .child(DisclosureChevron::new(("turn-summary-chevron", turn), expanded))
                            .child(div().min_w_0().truncate().child(label)),
                    ),
            )
            .child(div().w_full().h(px(1.)).bg(p.border().opacity(0.5)))
    }
}
