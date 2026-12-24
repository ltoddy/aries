use std::error::Error;
use std::time::Duration;

use gpui_kit::assets::IconName;
use gpui_kit::component::WindowExt;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::notification::Notification;
use gpui_kit::{Anchor, App, ClipboardItem, SharedString, Window};

use crate::i18n::app as text;

pub fn init() {
    let _ = tracing_subscriber::fmt().with_target(false).with_writer(std::io::stderr).try_init();
}

pub fn details(error: &(dyn Error + 'static)) -> String {
    let mut message = error.to_string();
    let mut source = error.source();
    while let Some(error) = source {
        let cause = error.to_string();
        if !message.ends_with(&cause) {
            message.push_str(": ");
            message.push_str(&cause);
        }
        source = error.source();
    }
    message
}

pub fn log(title: impl AsRef<str>, error: &(dyn Error + 'static)) {
    let title = title.as_ref();
    tracing::error!(operation = title, error = %details(error), "操作失败");
}

pub fn report(
    title: SharedString,
    error: &(dyn Error + 'static),
    window: &mut Window,
    cx: &mut App,
) {
    log(title.as_str(), error);
    let details = text::error_details(&title, details(error));
    let key = SharedString::from(details.clone());
    window.push_notification(
        Notification::error(error.to_string())
            .title(title)
            .id1::<Notification>(key)
            .placement(Anchor::TopRight)
            .action(move |_, window, cx| {
                let details = details.clone();
                let copied = window.use_keyed_state(
                    SharedString::from(format!("copy-error-details:{details}")),
                    cx,
                    |_, _| false,
                );
                let copied_now = *copied.read(cx);
                let button = Button::new("copy-error-details")
                    .ghost()
                    .icon(if copied_now { IconName::Check } else { IconName::Copy })
                    .label(text::copy_details());
                if copied_now {
                    button
                } else {
                    button.on_click(move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(details.clone()));
                        copied.update(cx, |copied, cx| {
                            *copied = true;
                            cx.notify();
                        });
                        let copied = copied.clone();
                        cx.spawn(async move |cx| {
                            cx.background_executor().timer(Duration::from_secs(2)).await;
                            copied.update(cx, |copied, cx| {
                                *copied = false;
                                cx.notify();
                            });
                        })
                        .detach();
                    })
                }
            }),
        cx,
    );
}
