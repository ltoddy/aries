use aries_settings::{Setting, SettingLoader};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{ActiveTheme, Disableable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use tokio::runtime::Handle;

use crate::i18n::settings as text;
use crate::model_form::ModelForm;
use crate::workspace::settings::load_shared_setting;
use crate::{Quit, error};

pub struct Setup {
    loader: SettingLoader,
    runtime: Handle,
    nickname: String,
}

impl Setup {
    pub fn new(loader: SettingLoader, runtime: Handle, nickname: String) -> Self {
        Self { loader, runtime, nickname }
    }

    pub fn open(self, cx: &mut App, on_saved: impl FnOnce(AnyWindowHandle, &mut App) + 'static) {
        let window = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
            cx.new(|cx| SetupView::new(self, Box::new(on_saved), window, cx))
        });
        cx.spawn(async move |cx| {
            let opened = window.await;
            cx.update(|cx| match opened {
                Ok(_) => cx.activate(true),
                Err(source) => {
                    error::log("无法打开首次配置窗口", source.as_ref());
                    cx.quit();
                },
            });
        })
        .detach();
    }
}

fn window_options(cx: &mut App) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(560.), px(620.)),
            cx,
        ))),
        window_min_size: Some(size(px(420.), px(400.))),
        titlebar: Some(TitlebarOptions {
            title: Some(text::setup_title().into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

type OnSaved = Box<dyn FnOnce(AnyWindowHandle, &mut App)>;

struct SetupView {
    loader: SettingLoader,
    runtime: Handle,
    on_saved: Option<OnSaved>,
    nickname: Entity<InputState>,
    model_form: Entity<ModelForm>,
    saving: bool,
    error: Option<SharedString>,
    _submit: Vec<Subscription>,
}

impl SetupView {
    fn new(setup: Setup, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nickname = cx.new(|cx| InputState::new(window, cx).default_value(setup.nickname));
        let model_form = cx.new(|cx| ModelForm::new(None, setup.runtime.clone(), window, cx));
        let submit = std::iter::once(&nickname)
            .chain(model_form.read(cx).inputs().iter())
            .map(|input| {
                cx.subscribe_in(input, window, |_, _, event, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        let view = cx.weak_entity();
                        window.defer(cx, move |window, cx| {
                            let _ = view.update(cx, |view, cx| view.save(window, cx));
                        });
                    }
                })
            })
            .collect();
        let view = cx.weak_entity();
        window.on_window_should_close(cx, move |window, cx| {
            if view.upgrade().is_some_and(|view| view.read(cx).saving) {
                return false;
            }
            window.defer(cx, |_, cx| cx.quit());
            false
        });
        window.on_next_frame({
            let nickname = nickname.clone();
            move |window, cx| nickname.update(cx, |input, cx| input.focus(window, cx))
        });
        Self {
            loader: setup.loader,
            runtime: setup.runtime,
            on_saved: Some(on_saved),
            nickname,
            model_form,
            saving: false,
            error: None,
            _submit: submit,
        }
    }

    fn setting(&self, cx: &App) -> Result<Setting, &'static str> {
        let nickname = self.nickname.read(cx).value();
        let nickname = nickname.trim();
        if nickname.is_empty() {
            return Err(text::nickname_required());
        }
        let config = self.model_form.read(cx).draft(cx).map_err(|message| message())?;
        let mut setting = Setting::new(Some(nickname.to_owned()));
        setting.add_model(config);
        Ok(setting)
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let setting = match self.setting(cx) {
            Ok(setting) => setting,
            Err(message) => {
                self.error = Some(message.into());
                cx.notify();
                return;
            },
        };
        self.saving = true;
        self.error = None;
        cx.notify();
        let loader = self.loader.clone();
        let save = self.runtime.spawn(async move {
            load_shared_setting(&loader).await?;
            loader.save(&setting).await
        });
        cx.spawn_in(window, async move |view, cx| {
            let result = match save.await {
                Ok(result) => result.map_err(|source| source.to_string()),
                Err(source) => Err(source.to_string()),
            };
            let _ = view.update_in(cx, |view, window, cx| match result {
                Ok(()) => {
                    if let Some(on_saved) = view.on_saved.take() {
                        on_saved(window.window_handle(), cx);
                    }
                },
                Err(message) => {
                    view.saving = false;
                    view.error = Some(text::setup_save_failed(message).into());
                    cx.notify();
                },
            });
        })
        .detach();
    }
}

impl Render for SetupView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let nickname =
            div().flex().flex_col().gap_1().child(div().text_sm().child(text::nickname())).child(
                Input::new(&self.nickname).aria_label(text::nickname()).disabled(self.saving),
            );
        let model_form = self.model_form.read(cx).render(
            self.saving,
            cx,
            cx.listener(|view, ix, window, cx| {
                if view.saving {
                    return;
                }
                view.model_form.update(cx, |form, cx| form.set_provider(*ix, window, cx));
                view.error = None;
                cx.notify();
            }),
        );
        div()
            .size_full()
            .overflow_y_scrollbar()
            .id("first-run-setup")
            .bg(theme.background)
            .text_color(theme.foreground)
            .on_action(cx.listener(|view, _: &Quit, _, cx| {
                if !view.saving {
                    cx.quit();
                }
            }))
            .child(
                div()
                    .mx_auto()
                    .w_full()
                    .max_w(rems(30.))
                    .flex()
                    .flex_col()
                    .gap_4()
                    .p_6()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(text::setup_welcome()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child(text::setup_hint()),
                    )
                    .child(nickname)
                    .child(model_form)
                    .when_some(self.error.clone(), |form, message| {
                        form.child(div().text_sm().text_color(theme.danger).child(message))
                    })
                    .child(
                        div().flex().justify_end().child(
                            Button::new("save-first-model")
                                .primary()
                                .label(if self.saving {
                                    text::saving()
                                } else {
                                    text::save_continue()
                                })
                                .loading(self.saving)
                                .disabled(self.saving)
                                .on_click(cx.listener(|view, _, window, cx| view.save(window, cx))),
                        ),
                    ),
            )
    }
}
