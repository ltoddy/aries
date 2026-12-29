use std::rc::Rc;
use std::time::Duration;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::i18n::conversation as text;
use crate::workspace::conversation::ClickHandler;
use crate::workspace::conversation::subagent_link::SubagentLink;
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
    on_toggle: Option<ClickHandler>,
    subagent_link: Option<(Rc<SubagentLink>, usize)>,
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
        Self {
            turn,
            live,
            expanded,
            outcome,
            palette,
            on_toggle: Some(Box::new(on_toggle)),
            subagent_link: None,
        }
    }

    pub fn awaiting_steps(turn: usize, palette: Palette) -> Self {
        Self {
            turn,
            live: true,
            expanded: false,
            outcome: WorkOutcome::default(),
            palette,
            on_toggle: None,
            subagent_link: None,
        }
    }

    pub fn with_subagent_link(mut self, link: Rc<SubagentLink>, index: usize) -> Self {
        self.subagent_link = Some((link, index));
        self
    }
}

fn animated_working_label(label: String) -> impl IntoElement {
    const DOTS: &str = "......";
    const STEPS: usize = 2 * (DOTS.len() - 1);
    const CYCLE: Duration = Duration::from_secs(2);

    div().whitespace_nowrap().with_animation(
        "working-dots",
        Animation::new(CYCLE).repeat().with_steps(STEPS),
        move |element, progress| {
            let step = (progress * STEPS as f32).round() as usize;
            let visible = DOTS.len() - step.abs_diff(DOTS.len() - 1);
            element.child(format!("{label}{}", &DOTS[..visible]))
        },
    )
}

impl RenderOnce for TurnSummary {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { turn, live, expanded, outcome, palette: p, on_toggle, subagent_link } = self;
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
        let accessibility_label = if on_toggle.is_some() {
            text::work_summary_action(action, &label)
        } else {
            label.clone()
        };
        let label = if live {
            animated_working_label(label).into_any_element()
        } else {
            StyledText::new(label).with_highlights(highlights).into_any_element()
        };
        let has_steps = on_toggle.is_some();
        div().w_full().min_w_0().flex().flex_col().gap_1().child(
            Button::new(("turn-summary", turn))
                .ghost()
                .xsmall()
                .w_full()
                .h_auto()
                .min_h_6()
                .px_0()
                .text_color(p.muted())
                .accessibility_label(accessibility_label)
                .when_some(on_toggle, |button, on_toggle| {
                    button.aria_expanded(expanded).on_click(on_toggle)
                })
                .when(!has_steps, |button| button.role(Role::Status).disabled(true).tab_stop(false))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xs()
                        .text_left()
                        .child(
                            div()
                                .flex()
                                .flex_shrink_0()
                                .when(!has_steps, |icon| icon.opacity(0.))
                                .child(DisclosureChevron::new(
                                    ("turn-summary-chevron", turn),
                                    expanded,
                                )),
                        )
                        .child(div().min_w_0().flex_1().whitespace_normal().child(label))
                        .when_some(subagent_link, |header, (link, index)| {
                            header.child(link.target(index))
                        }),
                ),
        )
    }
}
