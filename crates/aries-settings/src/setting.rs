use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::error::SettingError;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Setting {
    #[serde(default = "default_nickname")]
    nickname: String,

    #[serde(skip_serializing_if = "Option::is_none")]
    active: Option<String>,

    #[serde(default)]
    models: BTreeMap<String, ModelConfig>,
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
            models: BTreeMap::new(),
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

    pub fn models(&self) -> impl ExactSizeIterator<Item = (&str, &ModelConfig)> {
        self.models.iter().map(|(alias, model)| (alias.as_str(), model))
    }

    pub fn model(&self, alias: impl AsRef<str>) -> Option<&ModelConfig> {
        let alias = alias.as_ref();
        self.models.get(alias)
    }

    pub fn add_model(&mut self, alias: impl Into<String>, model: ModelConfig) {
        let alias = alias.into();
        self.models.insert(alias, model);
    }

    pub fn remove_model(&mut self, alias: impl AsRef<str>) -> Option<ModelConfig> {
        let alias = alias.as_ref();
        let model = self.models.remove(alias)?;
        if self.active.as_deref() == Some(alias) {
            self.active = None;
        }
        Some(model)
    }

    pub fn active_alias(&self) -> Option<&str> {
        self.active
            .as_deref()
            .or_else(|| self.models.first_key_value().map(|(alias, _)| alias.as_str()))
    }

    pub fn active_model(&self) -> Result<ModelConfig, SettingError> {
        let alias = self.active_alias().ok_or_else(SettingError::no_models_configured)?;
        self.model(alias).cloned().ok_or_else(|| SettingError::not_found(alias))
    }

    pub fn activate(&mut self, alias: impl AsRef<str>) -> Result<ModelConfig, SettingError> {
        let alias = alias.as_ref();

        let activated = self.model(alias).cloned().ok_or_else(|| SettingError::not_found(alias))?;

        self.active = Some(alias.to_owned());
        Ok(activated)
    }

    pub fn aliases(&self) -> Vec<String> {
        let mut aliases = Vec::with_capacity(self.models.len());
        for alias in self.models.keys() {
            aliases.push(alias.clone());
        }
        aliases
    }
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub enum ModelConfig {
    #[serde(rename = "azure")]
    Azure(Azure),
    #[serde(rename = "deepseek")]
    Deepseek(Deepseek),
    #[serde(rename = "openai")]
    OpenAI(OpenAI),
}

impl ModelConfig {
    pub fn azure(
        model: impl Into<String>,
        api_key: impl Into<String>,
        azure_endpoint: impl Into<String>,
        api_version: impl Into<String>,
    ) -> Self {
        let model = model.into();
        let api_key = api_key.into();
        let azure_endpoint = azure_endpoint.into();
        let api_version = api_version.into();

        Self::Azure(Azure { model, api_key, azure_endpoint, api_version })
    }

    pub fn deepseek(
        model: impl Into<String>,
        api_key: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Self {
        let model = model.into();
        let api_key = api_key.into();
        let base_url = base_url.into();

        Self::Deepseek(Deepseek { model, api_key, base_url })
    }

    pub fn openai(
        model: impl Into<String>,
        api_key: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Self {
        let model = model.into();
        let api_key = api_key.into();
        let base_url = base_url.into();

        Self::OpenAI(OpenAI { model, api_key, base_url })
    }

    pub fn model(&self) -> &str {
        match self {
            Self::Azure(Azure { model, .. }) => model,
            Self::Deepseek(Deepseek { model, .. }) => model,
            Self::OpenAI(OpenAI { model, .. }) => model,
        }
    }

    pub const fn provider(&self) -> Provider {
        match self {
            ModelConfig::Azure(_) => Provider::Azure,
            ModelConfig::Deepseek(_) => Provider::DeepSeek,
            ModelConfig::OpenAI(_) => Provider::OpenAI,
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
pub enum Provider {
    Azure,
    DeepSeek,
    OpenAI,
}

impl Provider {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Provider::Azure => "azure",
            Provider::DeepSeek => "deepseek",
            Provider::OpenAI => "openai",
        }
    }
}

impl Display for Provider {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_str())
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Azure {
    pub model: String,
    pub api_key: String,
    pub azure_endpoint: String,
    pub api_version: String,
}

impl std::fmt::Debug for Azure {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Azure")
            .field("model", &self.model)
            .field("azure_endpoint", &self.azure_endpoint)
            .field("api_version", &self.api_version)
            .finish()
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Deepseek {
    pub model: String,
    pub api_key: String,
    pub base_url: String,
}

impl std::fmt::Debug for Deepseek {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Deepseek")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish()
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct OpenAI {
    pub model: String,
    pub api_key: String,
    pub base_url: String,
}

impl std::fmt::Debug for OpenAI {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAI")
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish()
    }
}
