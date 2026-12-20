use gpui_kit::component::button::Button;
use gpui_kit::component::notification::Notification;
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, WindowExt};
use gpui_kit::prelude::*;
use gpui_kit::*;

use crate::error;
use crate::i18n::settings as text;
use crate::ipc::{Ipc, IpcError};
use crate::workspace::settings::ui::settings_row_chrome;

#[derive(Default)]
pub struct StorageSettings {
    progress: Option<text::Message>,
    estimate: Option<Result<u64, IpcError>>,
    cleanup_error: Option<IpcError>,
}

impl StorageSettings {
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.progress.is_some() {
            return;
        }
        self.progress = Some(text::estimating_space);
        self.estimate = None;
        cx.notify();
        let client = cx.global::<Ipc>().client();
        cx.spawn(async move |view, cx| {
            let estimate = cx.background_spawn(async move { client.reclaimable_space() }).await;
            if let Err(error) = &estimate {
                error::log(text::estimating_space(), error);
            }
            let _ = view.update(cx, |this, cx| {
                this.progress = None;
                this.estimate = Some(estimate);
                cx.notify();
            });
        })
        .detach();
    }

    fn can_reclaim(&self) -> bool {
        self.progress.is_none() && matches!(self.estimate, Some(Ok(bytes)) if bytes > 0)
    }

    fn confirm_cleanup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_reclaim() {
            return;
        }
        self.progress = Some(text::awaiting_deletion);
        cx.notify();
        let choice = window.prompt(
            PromptLevel::Warning,
            text::delete_logs_prompt(),
            Some(text::cannot_undo()),
            &[PromptButton::cancel(text::cancel()), PromptButton::new(text::delete())],
            cx,
        );
        cx.spawn_in(window, async move |view, cx| {
            let confirmed = matches!(choice.await, Ok(1));
            let _ = view.update_in(cx, |this, window, cx| {
                if confirmed {
                    this.reclaim_space(window, cx);
                } else {
                    this.progress = None;
                    cx.notify();
                }
            });
        })
        .detach();
    }

    fn reclaim_space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.progress = Some(text::reclaiming_space);
        self.cleanup_error = None;
        cx.notify();
        let client = cx.global::<Ipc>().client();
        cx.spawn_in(window, async move |view, cx| {
            let result =
                cx.background_executor().spawn(async move { client.reclaim_space() }).await;
            if let Err(error) = &result {
                error::log(text::reclaim_space_action(), error);
            }
            let _ = view.update_in(cx, |this, window, cx| {
                this.progress = None;
                match result {
                    Ok(bytes) => window.push_notification(
                        Notification::success(text::reclaimed_space(format_bytes(bytes)))
                            .placement(Anchor::TopRight),
                        cx,
                    ),
                    Err(error) => this.cleanup_error = Some(error),
                }
                this.refresh(cx);
            });
        })
        .detach();
    }
}

impl Render for StorageSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let muted = cx.theme().muted_foreground;
        let status = if let Some(message) = self.progress {
            Some((message().to_owned(), muted))
        } else {
            self.estimate.as_ref().map(|result| match result {
                Ok(0) => (text::no_reclaimable_space().to_owned(), muted),
                Ok(bytes) => (text::reclaimable_space(format_bytes(*bytes)), muted),
                Err(error) => (error.to_string(), cx.theme().danger),
            })
        };
        div().rounded(cx.theme().radius_tokens().lg).bg(cx.theme().group_box).child(
            settings_row_chrome(false, cx)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(text::session_logs()))
                        .child(div().text_xs().text_color(muted).child(text::session_logs_hint()))
                        .when_some(self.cleanup_error.as_ref(), |col, error| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().danger)
                                    .child(error.to_string()),
                            )
                        })
                        .when_some(status, |col, (message, color)| {
                            col.child(div().text_xs().text_color(color).child(message))
                        }),
                )
                .child(if matches!(self.estimate, Some(Err(_))) {
                    Button::new("settings-retry-estimate")
                        .small()
                        .label(text::retry_estimate())
                        .on_click(cx.listener(|this, _, _, cx| this.refresh(cx)))
                } else {
                    Button::new("settings-reclaim-space")
                        .small()
                        .label(text::reclaim_space_action())
                        .disabled(!self.can_reclaim())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.confirm_cleanup(window, cx)),
                        )
                }),
        )
    }
}

fn format_bytes(bytes: u64) -> String {
    let mut size = bytes as f64;
    let mut unit = "B";
    for next in ["kB", "MB", "GB", "TB", "PB", "EB"] {
        if size < 1000.0 {
            break;
        }
        size /= 1000.0;
        unit = next;
    }
    let rounded = (size * 10.0).round() / 10.0;
    format!("{rounded} {unit}")
}
