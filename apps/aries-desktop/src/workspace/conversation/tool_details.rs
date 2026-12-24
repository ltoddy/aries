use gpui_kit::base::SelectableText;
use gpui_kit::component::dialog::DialogButtonProps;
use gpui_kit::component::text::TextView;
use gpui_kit::component::{ActiveTheme, WindowExt};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use crate::copy::copy_button;
use crate::i18n::conversation as text;
use crate::workspace::SessionView;
use crate::workspace::conversation::model::display::code_block;
use crate::workspace::conversation::single_line;
use crate::workspace::settings::typography;

fn pretty(value: &serde_json::Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

impl SessionView {
    pub fn open_tool_details(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tool) = self.with_timeline(|_, conversation, _| {
            conversation.messages().get(index).and_then(|message| message.tool_call().cloned())
        }) else {
            return;
        };
        let call = tool.call();
        let id = SharedString::from(call.tool_call_id.to_string());
        let title = single_line(tool.title());
        let name =
            call.name.as_deref().filter(|name| !name.trim().is_empty()).map(SharedString::from);
        let input = call.raw_input.as_ref().map(pretty).map(SharedString::from);
        let output = call.raw_output.as_ref().map(pretty).map(SharedString::from);
        window.open_dialog(cx, move |dialog, _, cx| {
            let name = name.clone();
            let input = input.clone();
            let output = output.clone();
            let id = id.clone();
            dialog
                .title(div().min_w_0().pr_6().truncate().child(title.clone()))
                .centered()
                .width(cx.theme().font_size * 68.)
                .button_props(DialogButtonProps::default().ok_text(text::close()))
                .content(move |content, window, cx| {
                    let body = id.clone();
                    content.child(
                        div()
                            .id(SharedString::from(format!("tool-details:{body}")))
                            .max_h(
                                (window.viewport_size().height * 0.72)
                                    .min(cx.theme().font_size * 42.),
                            )
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_3()
                            .children(name.clone().map(|name| render_tool_name(name, cx)))
                            .child(ToolDetails::new(body, input.clone(), output.clone())),
                    )
                })
        });
    }
}

fn render_tool_name(name: SharedString, cx: &App) -> impl IntoElement {
    div()
        .flex()
        .items_baseline()
        .gap_2()
        .text_sm()
        .child(
            div().flex_shrink_0().text_color(cx.theme().muted_foreground).child(text::tool_name()),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family(cx.theme().mono_font_family.clone())
                .child(SelectableText::new("tool-name", name)),
        )
}

#[derive(IntoElement)]
struct ToolDetails {
    id: SharedString,
    input: Option<SharedString>,
    output: Option<SharedString>,
}

impl ToolDetails {
    fn new(id: SharedString, input: Option<SharedString>, output: Option<SharedString>) -> Self {
        Self { id, input, output }
    }
}

impl RenderOnce for ToolDetails {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, input, output } = self;
        let sections = [
            ("input", text::raw_input(), text::copy_raw_input(), input),
            ("output", text::raw_output(), text::copy_raw_output(), output),
        ];
        let entries = sections
            .into_iter()
            .filter_map(|(suffix, label, copy_label, text)| {
                let text = text?;
                Some(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .child(
                                    div()
                                        .text_sm()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(label),
                                )
                                .child(copy_button(
                                    SharedString::from(format!("{id}:copy:{suffix}")),
                                    text.clone(),
                                    copy_label,
                                )),
                        )
                        .child(
                            TextView::markdown(
                                SharedString::from(format!("{id}:{suffix}")),
                                code_block("json", text.as_str()),
                            )
                            .w_full()
                            .min_w_0()
                            .map(typography::style_markdown)
                            .selectable(true)
                            .scrollable(false),
                        ),
                )
            })
            .collect::<Vec<_>>();
        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_start()
            .gap_4()
            .when(entries.is_empty(), |body| {
                body.child(
                    div()
                        .text_sm()
                        .text_color(cx.theme().muted_foreground)
                        .child(text::no_raw_details()),
                )
            })
            .children(entries)
    }
}
