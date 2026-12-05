use gpui_kit::component::button::Button;
use gpui_kit::component::{ActiveTheme, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::i18n::session as text;
use crate::workspace::number;

#[derive(IntoElement)]
pub struct PetStatusCard {
    max_width: Pixels,
    today_usage: Option<u64>,
    waiting: Option<Button>,
    overlay: Option<AnyElement>,
}

impl PetStatusCard {
    pub fn new(max_width: Pixels, today_usage: Option<u64>, waiting: Option<Button>) -> Self {
        Self { max_width, today_usage, waiting, overlay: None }
    }

    pub fn with_overlay(mut self, overlay: impl IntoElement) -> Self {
        self.overlay = Some(overlay.into_any_element());
        self
    }
}

impl RenderOnce for PetStatusCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        v_flex()
            .relative()
            .flex_shrink_0()
            .max_w(self.max_width)
            .rounded(theme.radius_tokens().md)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .border_1()
            .border_color(theme.border)
            .children(self.today_usage.map(|today| {
                let unit = text::tokens_unit(today);
                h_flex()
                    .id("pet-usage")
                    .aria_label(text::today_usage(text::token_count(today, unit)))
                    .justify_center()
                    .gap_2()
                    .px_3()
                    .py_1()
                    .text_xs()
                    .whitespace_nowrap()
                    .child(div().text_color(theme.muted_foreground).child(text::today()))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .font_family(theme.mono_font_family.clone())
                            .child(number::compact(today)),
                    )
                    .child(div().text_color(theme.muted_foreground).child(unit))
            }))
            .children(self.waiting.map(|button| {
                div()
                    .p_1()
                    .when(self.today_usage.is_some(), |this| {
                        this.border_t_1().border_color(theme.border)
                    })
                    .child(button)
            }))
            .children(self.overlay)
    }
}
