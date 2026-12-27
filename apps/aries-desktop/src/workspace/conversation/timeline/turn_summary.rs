use gpui_kit::component::Sizable;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::*;

use crate::i18n::conversation as text;
use crate::workspace::conversation::ClickHandler;
use crate::workspace::conversation::text::DisclosureChevron;
use crate::workspace::conversation::timeline::turns::WorkOutcome;
use crate::workspace::settings::palette::Palette;

#[derive(IntoElement)]
pub struct TurnSummary {
    turn: usize,
    live: bool,
    expanded: bool,
    outcome: WorkOutcome,
    palette: Palette,
    on_toggle: ClickHandler,
}

impl TurnSummary {
    pub fn new(
        turn: usize,
        live: bool,
        expanded: bool,
        outcome: WorkOutcome,
        palette: Palette,
        on_toggle: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self { turn, live, expanded, outcome, palette, on_toggle: Box::new(on_toggle) }
    }
}

impl RenderOnce for TurnSummary {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { turn, live, expanded, outcome, palette: p, on_toggle } = self;
        let (label, color) = if live {
            (text::working().to_owned(), p.muted())
        } else {
            let successes = outcome.tool_successes();
            let failures = outcome.tool_failures();
            let interrupted = outcome.interrupted_tools();
            let compaction_failures = outcome.compaction_failures();
            let mut parts = vec![text::work_finished().to_owned()];
            if successes > 0 || failures > 0 {
                parts.push(text::tool_call_outcomes(successes, failures));
            }
            if interrupted > 0 {
                parts.push(text::interrupted_tool_calls(interrupted));
            }
            if compaction_failures > 0 {
                parts.push(text::compaction_failures(compaction_failures));
            }
            let color = if failures > 0 || interrupted > 0 || compaction_failures > 0 {
                p.danger()
            } else {
                p.muted()
            };
            (parts.join(" · "), color)
        };
        let action = if expanded { text::collapse_steps() } else { text::expand_steps() };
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
                    .h_auto()
                    .min_h_6()
                    .px_0()
                    .text_color(color)
                    .aria_expanded(expanded)
                    .accessibility_label(text::work_summary_action(action, &label))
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
                            .child(div().min_w_0().flex_1().whitespace_normal().child(label)),
                    ),
            )
            .child(div().w_full().h(px(1.)).bg(p.border().opacity(0.5)))
    }
}
