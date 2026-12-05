use aries_settings::{ModelConfig, Provider};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use url::Url;

use crate::i18n::settings as text;

static PROVIDERS: [Provider; 3] =
    [Provider::OpenAI, Provider::DeepSeek, Provider::OpenAICompatible(String::new())];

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

    pub fn draft(&self, cx: &App) -> Result<ModelConfig, text::Message> {
        let model = self.model.read(cx).value();
        let model = model.trim();
        if model.is_empty() {
            return Err(text::model_required);
        }
        let provider = match self.provider {
            Provider::OpenAI => Provider::OpenAI,
            Provider::DeepSeek => Provider::DeepSeek,
            Provider::OpenAICompatible(_) => {
                let name = self.provider_name.read(cx).value();
                let name = name.trim();
                if name.is_empty() {
                    return Err(text::provider_required);
                }
                Provider::OpenAICompatible(name.to_owned())
            },
        };
        let endpoint = self.endpoint.read(cx).value();
        let endpoint = match endpoint.trim() {
            "" => self.default_endpoint().ok_or(text::endpoint_required as text::Message)?,
            endpoint => endpoint,
        };
        if !Url::parse(endpoint)
            .is_ok_and(|url| matches!(url.scheme(), "https" | "http") && url.has_host())
        {
            return Err(text::invalid_endpoint);
        }
        let api_key = self.api_key.read(cx).unmask_value();
        let api_key = api_key.trim();
        if api_key.is_empty() {
            return Err(text::key_required);
        }
        Ok(ModelConfig::new(provider, model, api_key, endpoint))
    }

    pub fn set_provider(&mut self, ix: usize, window: &mut Window, cx: &mut App) {
        let Some(provider) = PROVIDERS.get(ix) else { return };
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
        let selected = PROVIDERS.iter().position(|provider| provider == &self.provider);
        let providers = RadioGroup::horizontal(("model-form-providers", self.model.entity_id()))
            .children(PROVIDERS.iter().map(|provider| match provider {
                Provider::OpenAI => Radio::new("OpenAI").label("OpenAI"),
                Provider::DeepSeek => Radio::new("DeepSeek").label("DeepSeek"),
                Provider::OpenAICompatible(_) => {
                    Radio::new("provider-compatible").label(text::compatible_provider())
                },
            }))
            .selected_index(selected)
            .disabled(disabled)
            .on_change(on_provider);
        let endpoint_hint = match self.default_endpoint() {
            Some(url) => text::default_endpoint(url),
            None => text::endpoint_required().to_owned(),
        };
        let input = |label: &'static str, state: &Entity<InputState>| {
            Input::new(state).aria_label(label).disabled(disabled)
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(Self::field(text::model_provider(), providers))
            .child(Self::field(text::model_name(), input(text::model_name(), &self.model)))
            .when(matches!(self.provider, Provider::OpenAICompatible(_)), |form| {
                form.child(Self::field(
                    text::provider_name(),
                    input(text::provider_name(), &self.provider_name),
                ))
            })
            .child(Self::field(
                text::endpoint(),
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(input(text::endpoint(), &self.endpoint))
                    .child(
                        div()
                            .text_sm()
                            .text_color(cx.theme().muted_foreground)
                            .child(endpoint_hint),
                    ),
            ))
            .child(Self::field(
                text::api_key(),
                input(text::api_key(), &self.api_key).mask_toggle(),
            ))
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
