use std::io::ErrorKind;
use std::sync::Arc;

use aries_settings::{Setting, SettingError, SettingLoader};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, Disableable};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tokio::runtime::Handle;
use tokio::sync::Mutex;

use crate::workspace::UserAvatar;

pub struct ProfileSettings {
    loader: Arc<Mutex<SettingLoader>>,
    runtime: Handle,
    nickname: Entity<InputState>,
    saving: bool,
    save_failed: bool,
    _input_events: Subscription,
}

impl ProfileSettings {
    pub fn new(
        loader: Arc<Mutex<SettingLoader>>,
        runtime: Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let value = cx.try_global::<UserAvatar>().map(|avatar| avatar.nickname().clone());
        let nickname =
            cx.new(|cx| InputState::new(window, cx).default_value(value.unwrap_or_default()));
        let input_events =
            cx.subscribe_in(&nickname, window, |this, _, event, window, cx| match event {
                InputEvent::Change => {
                    this.save_failed = false;
                    cx.notify();
                },
                InputEvent::PressEnter { .. } => cx.defer_in(window, Self::save),
                _ => {},
            });
        Self {
            loader,
            runtime,
            nickname,
            saving: false,
            save_failed: false,
            _input_events: input_events,
        }
    }

    fn can_save(&self, nickname: &str, cx: &App) -> bool {
        !self.saving
            && !nickname.is_empty()
            && cx
                .try_global::<UserAvatar>()
                .is_none_or(|avatar| avatar.nickname().as_ref() != nickname)
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = self.nickname.read(cx).value();
        let nickname = value.trim();
        if !self.can_save(nickname, cx) {
            return;
        }
        let nickname = SharedString::from(nickname.to_owned());
        let loader = self.loader.clone();
        let saved = nickname.clone();
        self.saving = true;
        self.save_failed = false;
        cx.notify();
        let save =
            self.runtime.spawn(async move { persist_nickname(&loader, saved.to_string()).await });
        cx.spawn_in(window, async move |view, cx| {
            let success = matches!(save.await, Ok(Ok(())));
            let _ = view.update_in(cx, |this, window, cx| {
                this.saving = false;
                this.save_failed = !success;
                if success {
                    this.nickname
                        .update(cx, |input, cx| input.set_value(nickname.clone(), window, cx));
                    cx.set_global(UserAvatar::new(nickname));
                }
                cx.notify();
            });
        })
        .detach();
    }
}

async fn persist_nickname(
    loader: &Mutex<SettingLoader>,
    nickname: String,
) -> Result<(), SettingError> {
    let loader = loader.lock().await;
    let mut setting = match loader.load().await {
        Ok(setting) => setting,
        Err(SettingError::Io { source, .. }) if source.kind() == ErrorKind::NotFound => {
            Setting::default()
        },
        Err(error) => return Err(error),
    };
    setting.set_nickname(nickname);
    loader.save(&setting).await
}

impl Render for ProfileSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.nickname.read(cx).value();
        let saving = self.saving;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("昵称"))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_3()
                    .rounded(cx.theme().radius_tokens().lg)
                    .bg(cx.theme().group_box)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().flex_1().min_w_0().child(
                                Input::new(&self.nickname).aria_label("昵称").disabled(saving),
                            ))
                            .child(
                                Button::new("save-nickname")
                                    .primary()
                                    .label(if saving { "正在保存…" } else { "保存昵称" })
                                    .disabled(!self.can_save(value.trim(), cx))
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.save(window, cx)),
                                    ),
                            ),
                    )
                    .when(self.save_failed, |form| {
                        form.child(
                            div()
                                .text_color(cx.theme().danger)
                                .child("无法保存昵称。请检查设置文件后重试。"),
                        )
                    }),
            )
    }
}
