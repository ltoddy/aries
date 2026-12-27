use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Sizable};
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
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { turn, live, expanded, outcome, palette: p, on_toggle } = self;
        let mut label = if live { text::working() } else { text::work_finished() }.to_owned();
        let mut highlights = Vec::new();
        if !live {
            let successes = outcome.tool_successes();
            let failures = outcome.tool_failures();
            if successes > 0 || failures > 0 {
                let succeeded = text::tool_call_successes(successes);
                let failed = text::tool_call_failures(failures);
                let tools = text::tool_call_outcomes(&succeeded, &failed);
                label.push_str(" · ");
                highlights.extend(
                    [(&succeeded, cx.theme().success), (&failed, p.danger())]
                        .into_iter()
                        .filter_map(|(part, color)| {
                            let start = label.len() + tools.find(part.as_str())?;
                            Some((start..start + part.len(), HighlightStyle::color(color)))
                        }),
                );
                highlights.sort_unstable_by_key(|(range, _)| range.start);
                label.push_str(&tools);
            }
            let compaction_failures = outcome.compaction_failures();
            if compaction_failures > 0 {
                label.push_str(" · ");
                let start = label.len();
                label.push_str(&text::compaction_failures(compaction_failures));
                highlights.push((start..label.len(), HighlightStyle::color(p.danger())));
            }
        }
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
                    .text_color(p.muted())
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
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .whitespace_normal()
                                    .child(StyledText::new(label).with_highlights(highlights)),
                            ),
                    ),
            )
            .child(div().w_full().h(px(1.)).bg(p.border().opacity(0.5)))
    }
}
