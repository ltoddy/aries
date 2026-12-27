use gpui_kit::component::ActiveTheme;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::*;
use gpui_kit::*;
use jiff::Span;
use jiff::civil::Date;

use crate::i18n::workspace as text;
use crate::workspace::usage::{UsageView, calendar, compact_tokens};

pub fn render(view: &UsageView, cx: &mut Context<UsageView>) -> AnyElement {
    let first = view.first_day();
    let last = view.last_day();
    let maximum =
        view.days().into_iter().flat_map(|days| days.values()).copied().max().unwrap_or(0);
    let primary = cx.theme().primary;
    let border = cx.theme().border;
    div()
        .flex()
        .items_start()
        .gap_2()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .pt_7()
                .border_t_1()
                .border_color(cx.theme().background)
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .children(text::weekdays().into_iter().map(|label| div().h_4().child(label))),
        )
        .child(
            div()
                .id("usage-heatmap")
                .role(Role::Grid)
                .aria_label(text::usage_heatmap(first, last))
                .aria_description(text::heatmap_navigation())
                .flex_1()
                .min_w_0()
                .overflow_x_scroll()
                .track_focus(&view.focus)
                .track_scroll(&view.scroll)
                .border_1()
                .border_color(border)
                .rounded(cx.theme().radius)
                .p_2()
                .focus_visible(move |style| style.border_color(primary))
                .on_key_down(cx.listener(|this, event, _, cx| this.navigate(event, cx)))
                .flex()
                .items_start()
                .gap_1()
                .children(calendar::heatmap_weeks(first, last).map(|week| {
                    div()
                        .id(SharedString::from(format!("usage-week-{}", week.start)))
                        .flex_shrink_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div().relative().h_4().w_4().child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .left_0()
                                    .w_12()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(
                                        week.month_label_date(first)
                                            .map(text::month)
                                            .unwrap_or_default(),
                                    ),
                            ),
                        )
                        .children(
                            week.days
                                .into_iter()
                                .map(|date| view.render_heatmap_day(date, maximum, cx)),
                        )
                })),
        )
        .into_any_element()
}

pub fn render_legend(cx: &App) -> Div {
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text::less())
        .children(
            [0.25, 0.45, 0.7, 1.]
                .into_iter()
                .map(|opacity| div().size_3().rounded_sm().bg(cx.theme().primary.opacity(opacity))),
        )
        .child(text::usage_scale())
}

impl UsageView {
    fn navigate(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let key = &event.keystroke;
        if key.modifiers.platform
            || key.modifiers.control
            || key.modifiers.alt
            || key.modifiers.shift
        {
            return;
        }
        let offset = match key.key.as_str() {
            "left" => -7,
            "right" => 7,
            "up" => -1,
            "down" => 1,
            "home" => {
                self.selected = self.first_day();
                0
            },
            "end" => {
                self.selected = self.last_day();
                0
            },
            _ => return,
        };
        if let Ok(date) = self.selected.checked_add(Span::new().days(offset)) {
            self.selected = date.clamp(self.first_day(), self.last_day());
        }
        self.scroll_to_selected();
        cx.stop_propagation();
        cx.notify();
    }

    fn render_heatmap_day(
        &self,
        date: Option<Date>,
        maximum: u64,
        cx: &Context<Self>,
    ) -> AnyElement {
        let Some(date) = date else {
            return div().size_4().into_any_element();
        };
        let usage = self.days().and_then(|days| days.get(&date)).copied();
        let theme = cx.theme();
        let primary = theme.primary;
        let color = usage
            .filter(|usage| *usage > 0)
            .map(|usage| {
                let level = if maximum == 0 { 1. } else { usage as f32 / maximum as f32 };
                primary.opacity(if level <= 0.25 {
                    0.25
                } else if level <= 0.5 {
                    0.45
                } else if level <= 0.75 {
                    0.7
                } else {
                    1.
                })
            })
            .unwrap_or(theme.muted);
        let label = text::day_usage(
            date,
            usage.map(compact_tokens).unwrap_or_else(|| text::no_record().into()),
        );
        let selected = self.selected == date;
        div()
            .id(SharedString::from(format!("usage-day-{date}")))
            .role(Role::GridCell)
            .aria_label(label.clone())
            .when(selected, |cell| cell.aria_active_descendant())
            .tooltip(move |window, cx| Tooltip::new(label.clone()).build(window, cx))
            .size_4()
            .rounded_sm()
            .border_1()
            .p(rems(0.0625))
            .border_color(if selected { primary } else { theme.border })
            .hover(move |style| style.border_color(primary).bg(primary.opacity(0.2)))
            .child(div().size_full().rounded_sm().bg(color))
            .on_click(cx.listener(move |this, _, window, cx| {
                this.selected = date;
                this.focus.focus(window, cx);
                cx.notify();
            }))
            .into_any_element()
    }
}
