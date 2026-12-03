use aries_settings::{ModelConfig, Provider};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use url::Url;

static PROVIDERS: [(Provider, &str); 3] = [
    (Provider::OpenAI, "OpenAI"),
    (Provider::DeepSeek, "DeepSeek"),
    (Provider::OpenAICompatible(String::new()), "OpenAI 兼容"),
];

pub struct ModelForm {
    provider: Provider,
    model: Entity<InputState>,
    provider_name: Entity<InputState>,
    endpoint: Entity<InputState>,
    api_key: Entity<InputState>,
}

impl ModelForm {
    pub fn new(existing: Option<&ModelConfig>, window: &mut Window, cx: &mut App) -> Self {
        let (provider, name) = match existing.map(|config| &config.provider) {
            None | Some(Provider::OpenAI) => (Provider::OpenAI, ""),
            Some(Provider::DeepSeek) => (Provider::DeepSeek, ""),
            Some(Provider::OpenAICompatible(name)) => {
                (Provider::OpenAICompatible(String::new()), name.as_str())
            },
        };
        let mut input =
            |value: &str| cx.new(|cx| InputState::new(window, cx).default_value(value.to_owned()));
        let model = input(existing.map_or("", |config| config.model.as_str()));
        let provider_name = input(name);
        let endpoint = input(existing.map_or("", |config| config.base_url.as_str()));
        let api_key = cx.new(|cx| {
            let key = existing.map(|config| config.api_key.clone()).unwrap_or_default();
            InputState::new(window, cx).default_value(key).masked(true)
        });
        Self { provider, model, provider_name, endpoint, api_key }
    }

    pub fn inputs(&self) -> [&Entity<InputState>; 4] {
        [&self.model, &self.provider_name, &self.endpoint, &self.api_key]
    }

    pub fn draft(&self, cx: &App) -> Result<ModelConfig, &'static str> {
        let model = self.model.read(cx).value();
        let model = model.trim();
        if model.is_empty() {
            return Err("请输入模型名称。");
        }
        let provider = match self.provider {
            Provider::OpenAI => Provider::OpenAI,
            Provider::DeepSeek => Provider::DeepSeek,
            Provider::OpenAICompatible(_) => {
                let name = self.provider_name.read(cx).value();
                let name = name.trim();
                if name.is_empty() {
                    return Err("请输入提供商名称。");
                }
                Provider::OpenAICompatible(name.to_owned())
            },
        };
        let endpoint = self.endpoint.read(cx).value();
        let endpoint = match endpoint.trim() {
            "" => self.default_endpoint().ok_or("请输入提供商的 HTTP 或 HTTPS 服务地址。")?,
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
        Ok(ModelConfig::new(provider, model, api_key, endpoint))
    }

    pub fn set_provider(&mut self, ix: usize, window: &mut Window, cx: &mut App) {
        let Some((provider, _)) = PROVIDERS.get(ix) else { return };
        if &self.provider == provider {
            return;
        }
        self.provider = provider.clone();
        self.provider_name.update(cx, |input, cx| input.set_value("", window, cx));
        self.endpoint.update(cx, |input, cx| input.set_value("", window, cx));
        self.api_key.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.set_masked(true, window, cx);
        });
    }

    pub fn render(
        &self,
        disabled: bool,
        cx: &App,
        on_provider: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Div {
        let selected = PROVIDERS.iter().position(|(provider, _)| provider == &self.provider);
        let providers = RadioGroup::horizontal(("model-form-providers", self.model.entity_id()))
            .children(PROVIDERS.iter().map(|(_, label)| *label))
            .selected_index(selected)
            .disabled(disabled)
            .on_change(on_provider);
        let endpoint_hint = match self.default_endpoint() {
            Some(url) => format!("留空时使用 {url}"),
            None => "请输入该提供商的 HTTP 或 HTTPS 服务地址。".to_owned(),
        };
        let input = |label: &'static str, state: &Entity<InputState>| {
            Input::new(state).aria_label(label).disabled(disabled)
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(Self::field("模型提供商", providers))
            .child(Self::field("模型名称", input("模型名称", &self.model)))
            .when(matches!(self.provider, Provider::OpenAICompatible(_)), |form| {
                form.child(Self::field("提供商名称", input("提供商名称", &self.provider_name)))
            })
            .child(Self::field(
                "服务地址",
                div().flex().flex_col().gap_1().child(input("服务地址", &self.endpoint)).child(
                    div().text_sm().text_color(cx.theme().muted_foreground).child(endpoint_hint),
                ),
            ))
            .child(Self::field("API 密钥", input("API 密钥", &self.api_key).mask_toggle()))
    }

    fn default_endpoint(&self) -> Option<&'static str> {
        match self.provider {
            Provider::OpenAI => Some("https://api.openai.com/v1"),
            Provider::DeepSeek => Some("https://api.deepseek.com"),
            Provider::OpenAICompatible(_) => None,
        }
    }

    fn field(label: &'static str, field: impl IntoElement) -> Div {
        div().flex().flex_col().gap_1().child(div().text_sm().child(label)).child(field)
    }
}
