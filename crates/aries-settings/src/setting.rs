use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::error::SettingError;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Setting {
    #[serde(default = "default_nickname")]
    nickname: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<(Provider, String)>,

    #[serde(default)]
    models: Vec<ModelConfig>,
}

#[inline]
fn default_nickname() -> String {
    whoami::realname().unwrap_or_default()
}

impl Default for Setting {
    fn default() -> Self {
        Self::new(None)
    }
}

impl Setting {
    pub fn new(nickname: Option<String>) -> Self {
        Self {
            nickname: nickname.unwrap_or_else(default_nickname),
            active: None,
            models: Vec::new(),
        }
    }

    pub fn nickname(&self) -> &str {
        &self.nickname
    }

    pub fn set_nickname(&mut self, nickname: impl Into<String>) {
        let nickname = nickname.into();
        self.nickname = nickname;
    }

    pub fn has_models(&self) -> bool {
        !self.models.is_empty()
    }

    pub fn models(&self) -> impl ExactSizeIterator<Item = &ModelConfig> {
        self.models.iter()
    }

    pub fn model(&self, provider: &Provider, model: impl AsRef<str>) -> Option<&ModelConfig> {
        let model = model.as_ref();
        self.models.iter().find(|config| config.key() == (provider, model))
    }

    pub fn add_model(&mut self, model: ModelConfig) {
        if let Some(existing) =
            self.models.iter_mut().find(|existing| existing.key() == model.key())
        {
            *existing = model;
        } else {
            self.models.push(model);
        }
    }

    pub fn remove_model(
        &mut self,
        provider: &Provider,
        model: impl AsRef<str>,
    ) -> Option<ModelConfig> {
        let model = model.as_ref();

        let index = self.models.iter().position(|config| config.key() == (provider, model))?;
        let model = self.models.remove(index);
        if self.active.as_ref().is_some_and(|(p, m)| (p, m.as_str()) == model.key()) {
            self.active = None;
        }
        Some(model)
    }

    pub fn active_key(&self) -> Option<(&Provider, &str)> {
        self.active
            .as_ref()
            .map(|(provider, model)| (provider, model.as_str()))
            .or_else(|| self.models.first().map(ModelConfig::key))
    }

    pub fn active_model(&self) -> Result<ModelConfig, SettingError> {
        let (provider, model) = self.active_key().ok_or_else(SettingError::no_models_configured)?;
        self.model(provider, model).cloned().ok_or_else(|| SettingError::not_found(provider, model))
    }

    pub fn activate(
        &mut self,
        provider: &Provider,
        model: &str,
    ) -> Result<ModelConfig, SettingError> {
        let activated = self
            .model(provider, model)
            .cloned()
            .ok_or_else(|| SettingError::not_found(provider, model))?;
        self.active = Some((provider.clone(), model.to_owned()));
        Ok(activated)
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct ModelConfig {
    pub provider: Provider,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
    #[serde(default = "default_context_window")]
    pub context_window: u64,
    #[serde(default = "default_effort")]
    pub effort: Effort,
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Effort {
    pub supported_levels: Vec<String>,
    pub default_level: String,
}

impl Effort {
    pub fn new(supported_levels: Vec<String>, default_level: String) -> Self {
        Self { supported_levels, default_level }
    }
}

impl Default for Effort {
    fn default() -> Self {
        Self {
            supported_levels: vec![
                "minimal".to_owned(),
                "low".to_owned(),
                "medium".to_owned(),
                "high".to_owned(),
                "xhigh".to_owned(),
                "max".to_owned(),
            ],
            default_level: "high".to_owned(),
        }
    }
}

const KIB: u64 = 1024;
pub const DEFAULT_CONTEXT_WINDOW: u64 = 500 * KIB;

const fn default_context_window() -> u64 {
    DEFAULT_CONTEXT_WINDOW
}

fn default_effort() -> Effort {
    Effort::default()
}

impl ModelConfig {
    pub fn new(
        provider: Provider,
        model: impl Into<String>,
        api_key: impl Into<String>,
        base_url: impl Into<String>,
        context_window: Option<u64>,
        effort: Effort,
    ) -> Self {
        let provider = match provider.as_str() {
            "openai" => Provider::OpenAI,
            "deepseek" => Provider::DeepSeek,
            _ => provider,
        };
        let context_window = context_window.unwrap_or(DEFAULT_CONTEXT_WINDOW);

        Self {
            provider,
            model: model.into(),
            api_key: api_key.into(),
            base_url: base_url.into(),
            context_window,
            effort,
        }
    }

    pub fn key(&self) -> (&Provider, &str) {
        (&self.provider, &self.model)
    }

    pub fn unique_key(&self) -> String {
        format!("{}/{}", self.provider, self.model)
    }
}

impl std::fmt::Debug for ModelConfig {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ModelConfig")
            .field("provider", &self.provider)
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish()
    }
}

#[derive(Clone, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    DeepSeek,
    OpenRouter,
    OpenAI,
    #[serde(untagged)]
    OpenAICompatible(String),
}

impl Provider {
    pub const fn all() -> [Provider; 4] {
        [
            Provider::OpenAI,
            Provider::DeepSeek,
            Provider::OpenRouter,
            Provider::OpenAICompatible(String::new()),
        ]
    }

    pub const fn as_str(&self) -> &str {
        match self {
            Provider::DeepSeek => "deepseek",
            Provider::OpenRouter => "openrouter",
            Provider::OpenAI => "openai",
            Provider::OpenAICompatible(name) => name.as_str(),
        }
    }

    pub const fn default_base_url(&self) -> Option<&'static str> {
        match self {
            Provider::DeepSeek => Some("https://api.deepseek.com"),
            Provider::OpenRouter => Some("https://openrouter.ai/api/v1/"),
            Provider::OpenAI => Some("https://api.openai.com/v1"),
            Provider::OpenAICompatible(_) => None,
        }
    }
}

impl Display for Provider {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}
