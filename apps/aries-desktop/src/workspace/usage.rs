mod calendar;
mod heatmap;
mod load;

use std::collections::BTreeMap;

use gpui_kit::assets::IconName;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, Sizable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use jiff::ZonedDateTime;
use jiff::civil::Date;

use self::load::{LoadUsageError, UsageData, load_usage};
use crate::i18n::workspace as text;
use crate::ipc::Ipc;
use crate::workspace::number;

fn exact_tokens(count: u64) -> String {
    if count == 1 { text::one_token().into() } else { text::tokens(count) }
}

fn compact_tokens(count: u64) -> String {
    if count == 1 { text::one_token().into() } else { text::tokens(number::compact(count)) }
}

enum LoadState {
    Idle,
    Loading,
    Ready,
    Failed(LoadUsageError),
}

impl LoadState {
    fn idle() -> Self {
        Self::Idle
    }

    fn loading() -> Self {
        Self::Loading
    }

    fn ready() -> Self {
        Self::Ready
    }

    fn failed(error: LoadUsageError) -> Self {
        Self::Failed(error)
    }
}

pub struct UsageView {
    data: Option<UsageData>,
    state: LoadState,
    today: Date,
    selected: Date,
    focus: FocusHandle,
    scroll: ScrollHandle,
    _task: Option<Task<()>>,
}

impl UsageView {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let today = ZonedDateTime::now().date();
        Self {
            data: None,
            state: LoadState::idle(),
            today,
            selected: today,
            focus: cx.focus_handle().tab_stop(true),
            scroll: ScrollHandle::new(),
            _task: None,
        }
    }

    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        self.scroll_to_selected();
        if matches!(self.state, LoadState::Idle) || self.today != ZonedDateTime::now().date() {
            self.refresh(window, cx);
        }
    }

    fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._task = None;
        let today = ZonedDateTime::now().date();
        self.today = today;
        self.selected = self.selected.clamp(self.first_day(), self.last_day());
        self.scroll_to_selected();
        self.data = None;
        self.state = LoadState::loading();
        let client = cx.global::<Ipc>().client();
        let background = cx.background_executor().spawn(async move { load_usage(&client) });
        self._task = Some(cx.spawn_in(window, async move |this, cx| {
            let result = background.await;
            let _ = this.update_in(cx, |this, _, cx| {
                match result {
                    Ok(data) => {
                        this.data = Some(data);
                        this.state = LoadState::ready();
                    },
                    Err(error) => {
                        crate::error::log("无法读取用量", &error);
                        this.state = LoadState::failed(error);
                    },
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn days(&self) -> Option<&BTreeMap<Date, u64>> {
        self.data.as_ref().map(UsageData::days)
    }

    fn first_day(&self) -> Date {
        calendar::first_day(self.today)
    }

    fn last_day(&self) -> Date {
        self.today
    }

    fn scroll_to_selected(&self) {
        let week = calendar::week_index(self.first_day(), self.selected);
        self.scroll.scroll_to_item(week);
    }

    fn render_summary(&self, cx: &App) -> AnyElement {
        let total = self
            .days()
            .map(|days| days.values().fold(0u64, |total, tokens| total.saturating_add(*tokens)));
        let value = total.map(compact_tokens).unwrap_or_else(|| "—".into());
        let exact = total.map(exact_tokens).unwrap_or_else(|| text::not_loaded().into());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div().text_xs().text_color(cx.theme().muted_foreground).child(text::yearly_total()),
            )
            .child(
                div()
                    .id("usage-total")
                    .aria_label(text::yearly_total_value(&exact))
                    .tooltip(move |window, cx| Tooltip::new(exact.clone()).build(window, cx))
                    .text_lg()
                    .font_weight(FontWeight::MEDIUM)
                    .child(value),
            )
            .into_any_element()
    }

    fn render_detail(&self, cx: &App) -> AnyElement {
        let usage = self.days().and_then(|days| days.get(&self.selected));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .border_t_1()
            .border_color(cx.theme().border)
            .pt_4()
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(text::daily_detail(self.selected)),
            )
            .child(match usage {
                Some(tokens) => {
                    let exact = exact_tokens(*tokens);
                    div()
                        .id("usage-day-total")
                        .aria_label(text::day_usage(self.selected, &exact))
                        .tooltip(move |window, cx| Tooltip::new(exact.clone()).build(window, cx))
                        .child(compact_tokens(*tokens))
                        .into_any_element()
                },
                None => div()
                    .text_color(cx.theme().muted_foreground)
                    .child(if self.data.is_some() { text::no_record() } else { text::not_loaded() })
                    .into_any_element(),
            })
            .into_any_element()
    }
}

impl Render for UsageView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let loading = matches!(self.state, LoadState::Loading);
        let first = self.first_day();
        let last = self.last_day();
        div()
            .id("usage-page")
            .size_full()
            .min_h_0()
            .overflow_y_scroll()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .w_full()
                    .max_w(rems(72.))
                    .mx_auto()
                    .min_w_0()
                    .p_6()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(text::past_year(first, last)),
                            )
                            .child(
                                Button::new("refresh-usage")
                                    .ghost()
                                    .small()
                                    .label(if loading { text::loading() } else { text::refresh() })
                                    .icon(Icon::new(IconName::RefreshCw))
                                    .disabled(loading)
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.refresh(window, cx)),
                                    ),
                            ),
                    )
                    .child(self.render_summary(cx))
                    .when(loading, |view| {
                        view.child(
                            div()
                                .text_color(cx.theme().muted_foreground)
                                .child(text::loading_usage()),
                        )
                    })
                    .when_some(
                        match &self.state {
                            LoadState::Failed(error) => Some(error),
                            _ => None,
                        },
                        |view, error| {
                            view.child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_color(cx.theme().danger)
                                            .child(text::usage_error(crate::error::details(error))),
                                    )
                                    .child(
                                        Button::new("retry-usage")
                                            .small()
                                            .outline()
                                            .label(text::retry())
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.refresh(window, cx)
                                            })),
                                    ),
                            )
                        },
                    )
                    .when(
                        matches!(self.state, LoadState::Ready)
                            && self.days().is_none_or(BTreeMap::is_empty),
                        |view| {
                            view.child(
                                div()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(text::no_usage()),
                            )
                        },
                    )
                    .child(heatmap::render(self, cx))
                    .child(heatmap::render_legend(cx))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(text::usage_keyboard()),
                    )
                    .child(self.render_detail(cx))
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(text::usage_timezone()),
                    ),
            )
    }
}
