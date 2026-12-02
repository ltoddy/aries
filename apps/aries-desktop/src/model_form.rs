use aries_settings::{ModelConfig, Provider};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::radio::RadioGroup;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use url::Url;

const PROVIDERS: [Provider; 3] = [Provider::OpenAI, Provider::Azure, Provider::DeepSeek];
const DEFAULT_AZURE_API_VERSION: &str = "2024-10-21";

pub struct ModelForm {
    provider: Provider,
    model: Entity<InputState>,
    alias: Entity<InputState>,
    endpoint: Entity<InputState>,
    api_version: Entity<InputState>,
    api_key: Entity<InputState>,
}

impl ModelForm {
    pub fn new(existing: Option<(&str, &ModelConfig)>, window: &mut Window, cx: &mut App) -> Self {
        let (alias, config) = existing.unzip();
        let provider = config.map_or(Provider::OpenAI, ModelConfig::provider);
        let model = config.map_or("", ModelConfig::model);
        let (endpoint, api_key, api_version) = match config {
            Some(ModelConfig::Azure(config)) => (
                config.azure_endpoint.as_str(),
                config.api_key.as_str(),
                config.api_version.as_str(),
            ),
            Some(ModelConfig::OpenAI(config)) => {
                (config.base_url.as_str(), config.api_key.as_str(), DEFAULT_AZURE_API_VERSION)
            },
            Some(ModelConfig::Deepseek(config)) => {
                (config.base_url.as_str(), config.api_key.as_str(), DEFAULT_AZURE_API_VERSION)
            },
            None => ("", "", DEFAULT_AZURE_API_VERSION),
        };
        let model = cx.new(|cx| InputState::new(window, cx).default_value(model.to_owned()));
        let alias = cx.new(|cx| {
            InputState::new(window, cx).default_value(alias.unwrap_or_default().to_owned())
        });
        let endpoint = cx.new(|cx| InputState::new(window, cx).default_value(endpoint.to_owned()));
        let api_version =
            cx.new(|cx| InputState::new(window, cx).default_value(api_version.to_owned()));
        let api_key =
            cx.new(|cx| InputState::new(window, cx).default_value(api_key.to_owned()).masked(true));
        Self { provider, model, alias, endpoint, api_version, api_key }
    }

    pub fn inputs(&self) -> [&Entity<InputState>; 5] {
        [&self.model, &self.alias, &self.endpoint, &self.api_version, &self.api_key]
    }

    pub fn draft(&self, cx: &App) -> Result<(String, ModelConfig), &'static str> {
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
        let endpoint = self.endpoint.read(cx).value();
        let endpoint = match endpoint.trim() {
            "" => Self::default_endpoint(self.provider).ok_or("请输入 Azure 资源地址。")?,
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
        let config = match self.provider {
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
        Ok((alias.to_owned(), config))
    }

    pub fn set_provider(&mut self, ix: usize) {
        if let Some(&provider) = PROVIDERS.get(ix) {
            self.provider = provider;
        }
    }

    pub fn render(
        &self,
        disabled: bool,
        cx: &App,
        on_provider: impl Fn(&usize, &mut Window, &mut App) + 'static,
    ) -> Div {
        let selected =
            PROVIDERS.iter().position(|provider| provider.as_str() == self.provider.as_str());
        let providers = RadioGroup::horizontal(("model-form-providers", self.model.entity_id()))
            .children(PROVIDERS.map(Self::provider_label))
            .selected_index(selected)
            .disabled(disabled)
            .on_change(on_provider);
        let endpoint_hint = match Self::default_endpoint(self.provider) {
            Some(endpoint) => format!("留空时使用 {endpoint}"),
            None => "例如 https://<资源名>.openai.azure.com".to_owned(),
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
            .child(Self::field("模型别名", input("模型别名", &self.alias)))
            .child(Self::field(
                "服务地址",
                div().flex().flex_col().gap_1().child(input("服务地址", &self.endpoint)).child(
                    div().text_sm().text_color(cx.theme().muted_foreground).child(endpoint_hint),
                ),
            ))
            .when(matches!(self.provider, Provider::Azure), |form| {
                form.child(Self::field("API 版本", input("API 版本", &self.api_version)))
            })
            .child(Self::field("API 密钥", input("API 密钥", &self.api_key).mask_toggle()))
    }

    pub fn provider_label(provider: Provider) -> &'static str {
        match provider {
            Provider::OpenAI => "OpenAI",
            Provider::Azure => "Azure OpenAI",
            Provider::DeepSeek => "DeepSeek",
        }
    }

    fn default_endpoint(provider: Provider) -> Option<&'static str> {
        match provider {
            Provider::OpenAI => Some("https://api.openai.com/v1"),
            Provider::Azure => None,
            Provider::DeepSeek => Some("https://api.deepseek.com"),
        }
    }

    fn field(label: &'static str, field: impl IntoElement) -> Div {
        div().flex().flex_col().gap_1().child(div().text_sm().child(label)).child(field)
    }
}
