use aries_settings::{ModelConfig, Provider, Setting, SettingLoader};
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::component::{ActiveTheme, Disableable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use tokio::runtime::Handle;
use url::Url;

use crate::{Quit, error};

const PROVIDERS: [(Provider, &str, &str); 3] = [
    (Provider::OpenAI, "OpenAI", "https://api.openai.com/v1"),
    (Provider::Azure, "Azure OpenAI", "https://<资源名>.openai.azure.com"),
    (Provider::DeepSeek, "DeepSeek", "https://api.deepseek.com"),
];

pub struct Setup {
    loader: SettingLoader,
    runtime: Handle,
    nickname: String,
}

impl Setup {
    pub fn new(loader: SettingLoader, runtime: Handle, nickname: String) -> Self {
        Self { loader, runtime, nickname }
    }

    pub fn open(self, cx: &mut App, on_saved: impl FnOnce(&mut App) + 'static) {
        let opened = gpui_kit::open_window(window_options(cx), cx, |window, cx| {
            cx.new(|cx| SetupView::new(self, Box::new(on_saved), window, cx))
        });
        match opened {
            Ok(_) => cx.activate(true),
            Err(source) => {
                error::log("无法打开首次配置窗口", source.as_ref());
                cx.quit();
            },
        }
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
            title: Some("配置 Aries Desktop".into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

type OnSaved = Box<dyn FnOnce(&mut App)>;

struct SetupView {
    loader: SettingLoader,
    runtime: Handle,
    on_saved: Option<OnSaved>,
    nickname: Entity<InputState>,
    provider_ix: usize,
    model: Entity<InputState>,
    alias: Entity<InputState>,
    endpoint: Entity<InputState>,
    api_version: Entity<InputState>,
    api_key: Entity<InputState>,
    saving: bool,
    error: Option<SharedString>,
    _submit: Vec<Subscription>,
}

impl SetupView {
    fn new(setup: Setup, on_saved: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let nickname = cx.new(|cx| InputState::new(window, cx).default_value(setup.nickname));
        let model = cx.new(|cx| InputState::new(window, cx));
        let alias = cx.new(|cx| InputState::new(window, cx));
        let endpoint = cx.new(|cx| InputState::new(window, cx));
        let api_version = cx.new(|cx| InputState::new(window, cx).default_value("2024-10-21"));
        let api_key = cx.new(|cx| InputState::new(window, cx).masked(true));
        let submit = [&nickname, &model, &alias, &endpoint, &api_version, &api_key]
            .into_iter()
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
            provider_ix: 0,
            model,
            alias,
            endpoint,
            api_version,
            api_key,
            saving: false,
            error: None,
            _submit: submit,
        }
    }

    fn setting(&self, cx: &App) -> Result<Setting, &'static str> {
        let nickname = self.nickname.read(cx).value();
        let nickname = nickname.trim();
        if nickname.is_empty() {
            return Err("请输入昵称。");
        }
        let model = self.model.read(cx).value();
        let model = model.trim();
        if model.is_empty() {
            return Err("请输入模型名称。");
        }
        let alias = self.alias.read(cx).value();
        let alias = alias.trim();
        if alias.is_empty() {
            return Err("请输入模型别名。");
        }
        let (provider, _, default_endpoint) = PROVIDERS[self.provider_ix];
        let endpoint = self.endpoint.read(cx).value();
        let endpoint = match endpoint.trim() {
            "" if matches!(provider, Provider::Azure) => return Err("请输入 Azure 资源地址。"),
            "" => default_endpoint,
            endpoint => endpoint,
        };
        if !Url::parse(endpoint)
            .is_ok_and(|url| matches!(url.scheme(), "https" | "http") && url.has_host())
        {
            return Err("请输入有效的 HTTP 或 HTTPS 服务地址。");
        }
        let api_key = self.api_key.read(cx).unmask_value();
        let api_key = api_key.trim();
        if api_key.is_empty() {
            return Err("请输入 API 密钥。");
        }
        let config = match provider {
            Provider::OpenAI => ModelConfig::openai(model, api_key, endpoint),
            Provider::DeepSeek => ModelConfig::deepseek(model, api_key, endpoint),
            Provider::Azure => {
                let version = self.api_version.read(cx).value();
                let version = version.trim();
                if version.is_empty() {
                    return Err("请输入 Azure API 版本。");
                }
                ModelConfig::azure(model, api_key, endpoint, version)
            },
        };
        let mut setting = Setting::new(Some(nickname.to_owned()));
        setting.add_model(alias, config);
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
        let save = self.runtime.spawn(async move { loader.save(&setting).await });
        cx.spawn_in(window, async move |view, cx| {
            let result = match save.await {
                Ok(result) => result.map_err(|source| source.to_string()),
                Err(source) => Err(source.to_string()),
            };
            let _ = view.update_in(cx, |view, window, cx| match result {
                Ok(()) => {
                    if let Some(on_saved) = view.on_saved.take() {
                        on_saved(cx);
                        window.remove_window();
                    }
                },
                Err(message) => {
                    view.saving = false;
                    view.error = Some(format!("无法保存配置：{message}").into());
                    cx.notify();
                },
            });
        })
        .detach();
    }

    fn field(label: &'static str, field: impl IntoElement) -> Div {
        div().flex().flex_col().gap_1().child(div().text_sm().child(label)).child(field)
    }

    fn input(&self, label: &'static str, input: &Entity<InputState>) -> Input {
        Input::new(input).aria_label(label).disabled(self.saving)
    }
}

impl Render for SetupView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let (provider, _, endpoint) = PROVIDERS[self.provider_ix];
        let azure = matches!(provider, Provider::Azure);
        let providers = RadioGroup::horizontal("setup-providers")
            .children(PROVIDERS.map(|(_, name, _)| name))
            .selected_index(Some(self.provider_ix))
            .disabled(self.saving)
            .on_change(cx.listener(|view, ix, _, cx| {
                view.provider_ix = *ix;
                view.error = None;
                cx.notify();
            }));
        div()
            .id("first-run-setup")
            .size_full()
            .overflow_y_scroll()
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
                            .child("欢迎使用 Aries Desktop"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(theme.muted_foreground)
                            .child("设置昵称并添加一个模型，即可开始对话。"),
                    )
                    .child(Self::field("昵称", self.input("昵称", &self.nickname)))
                    .child(Self::field("模型提供商", providers))
                    .child(Self::field("模型名称", self.input("模型名称", &self.model)))
                    .child(Self::field("模型别名", self.input("模型别名", &self.alias)))
                    .child(Self::field(
                        "服务地址",
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(self.input("服务地址", &self.endpoint))
                            .child(div().text_sm().text_color(theme.muted_foreground).child(
                                if azure {
                                    format!("例如 {endpoint}")
                                } else {
                                    format!("留空时使用 {endpoint}")
                                },
                            )),
                    ))
                    .when(azure, |form| {
                        form.child(Self::field(
                            "API 版本",
                            self.input("API 版本", &self.api_version),
                        ))
                    })
                    .child(Self::field(
                        "API 密钥",
                        self.input("API 密钥", &self.api_key).mask_toggle(),
                    ))
                    .when_some(self.error.clone(), |form, message| {
                        form.child(div().text_sm().text_color(theme.danger).child(message))
                    })
                    .child(
                        div().flex().justify_end().child(
                            Button::new("save-first-model")
                                .primary()
                                .label(if self.saving { "正在保存" } else { "保存并继续" })
                                .loading(self.saving)
                                .disabled(self.saving)
                                .on_click(cx.listener(|view, _, window, cx| view.save(window, cx))),
                        ),
                    ),
            )
    }
}
