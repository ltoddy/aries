use std::path::PathBuf;
use std::sync::Arc;

use aries_settings::{SettingError, SettingLoader};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{ActiveTheme, Disableable, Sizable, Size};
use gpui_kit::prelude::*;
use gpui_kit::*;
use tokio::runtime::Handle;
use tokio::sync::Mutex;

use crate::i18n::settings as text;
use crate::workspace::UserAvatar;
use crate::workspace::settings::load_shared_setting;

pub struct ProfileSettings {
    loader: Arc<Mutex<SettingLoader>>,
    runtime: Handle,
    nickname: Entity<InputState>,
    saving: bool,
    save_failed: bool,
    avatar_path: PathBuf,
    uploading_avatar: bool,
    avatar_error: Option<text::Message>,
    _input_events: Subscription,
}

impl ProfileSettings {
    pub fn new(
        loader: Arc<Mutex<SettingLoader>>,
        runtime: Handle,
        avatar_path: impl Into<PathBuf>,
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
            avatar_path: avatar_path.into(),
            uploading_avatar: false,
            avatar_error: None,
            _input_events: input_events,
        }
    }

    fn can_save(&self, nickname: impl AsRef<str>, cx: &App) -> bool {
        let nickname = nickname.as_ref();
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
                    cx.update_default_global::<UserAvatar, _>(|avatar, _| {
                        avatar.set_nickname(nickname);
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn upload_avatar(&mut self, cx: &mut Context<Self>) {
        if self.uploading_avatar {
            return;
        }
        let selection = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(text::choose_avatar().into()),
        });
        let destination = self.avatar_path.clone();
        self.uploading_avatar = true;
        self.avatar_error = None;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = match selection.await {
                Ok(Ok(paths)) => {
                    if let Some(source) = paths.and_then(|paths| paths.into_iter().next()) {
                        cx.background_spawn(async move { UserAvatar::save(source, destination) })
                            .await
                            .map(Some)
                            .map_err(|error| {
                                tracing::warn!(%error, "无法保存头像");
                                text::avatar_save_failed as text::Message
                            })
                    } else {
                        Ok(None)
                    }
                },
                _ => Err(text::picker_failed as text::Message),
            };
            let _ = view.update(cx, |this, cx| {
                this.uploading_avatar = false;
                match result {
                    Ok(Some(image)) => {
                        cx.update_default_global::<UserAvatar, _>(|avatar, _| {
                            avatar.set_image(image);
                        });
                    },
                    Ok(None) => {},
                    Err(message) => this.avatar_error = Some(message),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn render_avatar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(text::avatar()))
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
                            .gap_3()
                            .child(
                                cx.try_global::<UserAvatar>()
                                    .map_or_else(
                                        || UserAvatar::default().element(),
                                        UserAvatar::element,
                                    )
                                    .with_size(Size::Medium),
                            )
                            .child(
                                Button::new("upload-avatar")
                                    .outline()
                                    .label(text::upload_avatar())
                                    .disabled(self.uploading_avatar)
                                    .loading(self.uploading_avatar)
                                    .on_click(cx.listener(|this, _, _, cx| this.upload_avatar(cx))),
                            ),
                    )
                    .when_some(self.avatar_error, |form, message| {
                        form.child(div().text_color(cx.theme().danger).child(message()))
                    }),
            )
    }
}

async fn persist_nickname(
    loader: &Mutex<SettingLoader>,
    nickname: String,
) -> Result<(), SettingError> {
    let loader = loader.lock().await;
    let mut setting = load_shared_setting(&loader).await?;
    setting.set_nickname(nickname);
    loader.save(&setting).await
}

impl Render for ProfileSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.render_avatar(cx))
            .child(self.render_nickname(cx))
    }
}

impl ProfileSettings {
    fn render_nickname(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let value = self.nickname.read(cx).value();
        let saving = self.saving;
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().font_weight(FontWeight::SEMIBOLD).child(text::nickname()))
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
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.nickname)
                                        .aria_label(text::nickname())
                                        .disabled(saving),
                                ),
                            )
                            .child(
                                Button::new("save-nickname")
                                    .primary()
                                    .label(if saving {
                                        text::saving()
                                    } else {
                                        text::save_nickname()
                                    })
                                    .disabled(!self.can_save(value.trim(), cx))
                                    .on_click(
                                        cx.listener(|this, _, window, cx| this.save(window, cx)),
                                    ),
                            ),
                    )
                    .when(self.save_failed, |form| {
                        form.child(
                            div().text_color(cx.theme().danger).child(text::nickname_save_failed()),
                        )
                    }),
            )
    }
}
