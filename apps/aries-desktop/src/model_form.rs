mod discovery;
mod suggestions;

use std::time::Duration;

use aries_settings::{ModelConfig, Provider};
use gpui_kit::component::ActiveTheme;
use gpui_kit::component::input::{Input, InputEvent, InputState, MoveDown};
use gpui_kit::component::list::ListState;
use gpui_kit::component::radio::{Radio, RadioGroup};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;
use tokio::runtime::Handle;
use tokio::task::JoinSet;
use url::Url;

use self::suggestions::ModelSuggestions;
use crate::i18n::settings as text;

pub struct ModelForm {
    provider: Provider,
    model: Entity<InputState>,
    provider_name: Entity<InputState>,
    endpoint: Entity<InputState>,
    api_key: Entity<InputState>,
    runtime: Handle,
    suggestions: Option<Entity<ListState<ModelSuggestions>>>,
    lookup_status: Option<text::Message>,
    lookup_task: Task<()>,
    endpoint_edited: bool,
    _credentials: [Subscription; 2],
}

impl ModelForm {
    pub fn new(
        existing: Option<&ModelConfig>,
        runtime: Handle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (provider, name) = match existing.map(|config| &config.provider) {
            None | Some(Provider::OpenAI) => (Provider::OpenAI, ""),
            Some(Provider::DeepSeek) => (Provider::DeepSeek, ""),
            Some(Provider::OpenRouter) => (Provider::OpenRouter, ""),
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
        let credentials = [
            cx.subscribe_in(&endpoint, window, |form, _, event, window, cx| match event {
                InputEvent::Change => {
                    form.endpoint_edited = true;
                    form.clear_lookup(cx);
                },
                InputEvent::Blur if form.endpoint_edited => form.refresh_models(window, cx),
                _ => {},
            }),
            cx.subscribe_in(&api_key, window, |form, _, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    form.refresh_models(window, cx);
                }
            }),
        ];
        let mut form = Self {
            provider,
            model,
            provider_name,
            endpoint,
            api_key,
            runtime,
            suggestions: None,
            lookup_status: None,
            lookup_task: Task::ready(()),
            endpoint_edited: false,
            _credentials: credentials,
        };
        form.refresh_models(window, cx);
        form
    }

    pub fn inputs(&self) -> [Entity<InputState>; 4] {
        [
            self.endpoint.clone(),
            self.api_key.clone(),
            self.model.clone(),
            self.provider_name.clone(),
        ]
    }

    fn endpoint_value(&self, cx: &App) -> Result<String, text::Message> {
        let input = self.endpoint.read(cx).value();
        let endpoint = match input.trim() {
            "" => self.default_endpoint().ok_or(text::endpoint_required as text::Message)?,
            endpoint => endpoint,
        };
        if !Url::parse(endpoint)
            .is_ok_and(|url| matches!(url.scheme(), "https" | "http") && url.has_host())
        {
            return Err(text::invalid_endpoint);
        }
        Ok(endpoint.to_owned())
    }

    fn clear_lookup(&mut self, cx: &mut Context<Self>) {
        self.lookup_task = Task::ready(());
        self.suggestions = None;
        self.lookup_status = None;
        cx.notify();
    }

    fn refresh_models(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_lookup(cx);
        self.endpoint_edited = false;
        let Ok(endpoint) = self.endpoint_value(cx) else { return };
        let key = self.api_key.read(cx).unmask_value();
        if key.trim().is_empty() {
            return;
        }
        self.lookup_status = Some(text::fetching_model_list);
        let runtime = self.runtime.clone();
        self.lookup_task = cx.spawn_in(window, async move |form, cx| {
            cx.background_executor().timer(Duration::from_millis(500)).await;
            let mut requests = JoinSet::new();
            requests.spawn_on(
                async move { discovery::fetch_models(endpoint, key.as_str()).await },
                &runtime,
            );
            let result = requests
                .join_next()
                .await
                .and_then(Result::ok)
                .unwrap_or(Err(text::model_list_unavailable));
            let _ = form.update_in(cx, |form, window, cx| {
                form.lookup_status = Some(match result {
                    Ok(models) if models.is_empty() => text::empty_model_list,
                    Ok(models) => {
                        let suggestions = ModelSuggestions::new(models, form.model.clone());
                        form.suggestions =
                            Some(cx.new(|cx| ListState::new(suggestions, window, cx)));
                        text::model_choice_hint
                    },
                    Err(message) => message,
                });
                cx.notify();
            });
        });
    }

    pub fn draft(&self, cx: &App) -> Result<ModelConfig, text::Message> {
        let model = self.model.read(cx).value();
        let model = model.trim();
        if model.is_empty() {
            return Err(text::model_required);
        }
        let provider = match self.provider {
            Provider::DeepSeek => Provider::DeepSeek,
            Provider::OpenRouter => Provider::OpenRouter,
            Provider::OpenAI => Provider::OpenAI,
            Provider::OpenAICompatible(_) => {
                let name = self.provider_name.read(cx).value();
                let name = name.trim();
                if name.is_empty() {
                    return Err(text::provider_required);
                }
                Provider::OpenAICompatible(name.to_owned())
            },
        };
        let endpoint = self.endpoint_value(cx)?;
        let api_key = self.api_key.read(cx).unmask_value();
        let api_key = api_key.trim();
        if api_key.is_empty() {
            return Err(text::key_required);
        }
        let (context_window, effort) = self
            .suggestions
            .as_ref()
            .and_then(|list| list.read(cx).delegate().model_metadata(model))
            .unwrap_or_default();
        let effort = effort.cloned().unwrap_or_default();
        Ok(ModelConfig::new(provider, model, api_key, endpoint, context_window, effort))
    }

    pub fn set_provider(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let providers = Provider::all();
        let Some(provider) = providers.get(ix) else { return };
        if &self.provider == provider {
            return;
        }
        self.provider = provider.clone();
        self.clear_lookup(cx);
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
        let selected = Provider::all().iter().position(|provider| provider == &self.provider);
        let providers = RadioGroup::horizontal(("model-form-providers", self.model.entity_id()))
            .children(Provider::all().iter().map(|provider| match provider {
                Provider::DeepSeek => Radio::new("DeepSeek").label("DeepSeek"),
                Provider::OpenRouter => Radio::new("OpenRouter").label("OpenRouter"),
                Provider::OpenAI => Radio::new("OpenAI").label("OpenAI"),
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
            .child(self.model_field(disabled, cx))
    }

    fn model_field(&self, disabled: bool, cx: &App) -> Div {
        let input = Input::new(&self.model).aria_label(text::model_name()).disabled(disabled);
        let input = if let Some(list) = self.suggestions.as_ref().filter(|_| !disabled) {
            let model = self.model.clone();
            let list = list.clone();
            div()
                .id(("model-suggestions-trigger", model.entity_id()))
                .child(input.list(&list))
                .on_click(move |_, window, cx| {
                    let query = model.read(cx).value();
                    list.update(cx, |list, cx| {
                        list.delegate_mut().show_all(query.trim().to_owned());
                        list.set_selected_index(None, window, cx);
                        cx.notify();
                    });
                    window.dispatch_action(Box::new(MoveDown), cx);
                })
                .into_any_element()
        } else {
            input.into_any_element()
        };
        Self::field(text::model_name(), input).when_some(self.lookup_status, |field, message| {
            field.child(div().text_sm().text_color(cx.theme().muted_foreground).child(message()))
        })
    }

    fn default_endpoint(&self) -> Option<&'static str> {
        match self.provider {
            Provider::DeepSeek => Some("https://api.deepseek.com"),
            Provider::OpenRouter => Some("https://openrouter.ai/api/v1"),
            Provider::OpenAI => Some("https://api.openai.com/v1"),
            Provider::OpenAICompatible(_) => None,
        }
    }

    fn field(label: &'static str, field: impl IntoElement) -> Div {
        div().flex().flex_col().gap_1().child(div().text_sm().child(label)).child(field)
    }
}
