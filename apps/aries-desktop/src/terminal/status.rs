use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::*;
use gpui_kit::{App, ClickEvent, Div, Window, div};

use crate::terminal::Status;

pub fn render(
    status: Status,
    input_error: Option<&str>,
    on_restart: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Option<Div> {
    let (message, restart) = match status {
        Status::Starting => ("正在启动 shell…".to_owned(), false),
        Status::Running => (input_error?.to_owned(), false),
        Status::Exited { code, signal } => {
            let message = signal.map_or_else(
                || format!("Shell 已退出（{code}）"),
                |signal| format!("Shell 已退出：{signal}"),
            );
            (message, true)
        },
        Status::Failed(error) => (format!("终端启动或运行失败：{error}"), true),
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
                        .label("重启 shell")
                        .on_click(on_restart),
                )
            }),
    )
}
