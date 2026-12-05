use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::*;
use gpui_kit::{App, ClickEvent, Div, Window, div};

use crate::i18n::tools as text;
use crate::terminal::Status;

pub fn render(
    status: Status,
    input_error: Option<&str>,
    on_restart: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Option<Div> {
    let (message, restart) = match status {
        Status::Starting => (text::starting_shell().to_owned(), false),
        Status::Running => (input_error?.to_owned(), false),
        Status::Exited { code, signal } => {
            let message = signal.map_or_else(|| text::shell_exited(code), text::shell_signal);
            (message, true)
        },
        Status::Failed(error) => (text::terminal_failed(error), true),
    };
    Some(
        div()
            .flex()
            .items_center()
            .gap_2()
            .px_2()
            .py_1()
            .text_sm()
            .child(div().flex_1().min_w_0().child(message))
            .when(restart, |view| {
                view.child(
                    Button::new("restart-terminal")
                        .ghost()
                        .label(text::restart_shell())
                        .on_click(on_restart),
                )
            }),
    )
}
