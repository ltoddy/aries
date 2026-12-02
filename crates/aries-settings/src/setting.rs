use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::error::SettingError;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Setting {
    #[serde(default = "default_nickname")]
    pub nickname: String,

    #[serde(default)]
    pub active: String,

    #[serde(default)]
    pub models: Vec<ModelConfig>,
}

#[inline]
fn default_nickname() -> String {
    whoami::realname().unwrap_or_default()
}

impl Default for Setting {
    fn default() -> Self {
        let nickname = whoami::realname().unwrap_or_default();

        Self { nickname, active: String::new(), models: Vec::new() }
    }
}

impl Setting {
    pub fn new(model: ModelConfig) -> Self {
        let nickname = whoami::realname().unwrap_or_default();

        Self { nickname, active: model.alias().to_owned(), models: vec![model] }
    }

    pub fn add_model(&mut self, model: ModelConfig) {
        if self.models.is_empty() {
            self.active = model.alias().to_owned();
        }
        self.models.push(model);
    }

    #[inline]
    pub fn active_model(&self) -> Result<ModelConfig, SettingError> {
        self.models
            .iter()
            .find(|m| m.alias() == self.active)
            .cloned()
            .ok_or_else(|| SettingError::not_found(self.active.clone()))
    }

    pub fn activate(&mut self, alias: impl AsRef<str>) -> Result<ModelConfig, SettingError> {
        let alias = alias.as_ref();

        let activated = self
            .models
            .iter()
            .find(|m| m.alias() == alias)
            .cloned()
            .ok_or_else(|| SettingError::not_found(alias))?;

        self.active = alias.to_owned();
        Ok(activated)
    }

    #[inline]
    pub fn aliases(&self) -> Vec<String> {
        self.models.iter().map(|m| m.alias().to_owned()).collect()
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
        alias: impl Into<String>,
        model: impl Into<String>,
        api_key: impl Into<String>,
        azure_endpoint: impl Into<String>,
        api_version: impl Into<String>,
    ) -> Self {
        let alias = alias.into();
        let model = model.into();
        let api_key = api_key.into();
        let azure_endpoint = azure_endpoint.into();
        let api_version = api_version.into();

        Self::Azure(Azure { alias, model, api_key, azure_endpoint, api_version })
    }

    pub fn deepseek(
        alias: impl Into<String>,
        model: impl Into<String>,
        api_key: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Self {
        let alias = alias.into();
        let model = model.into();
        let api_key = api_key.into();
        let base_url = base_url.into();

        Self::Deepseek(Deepseek { alias, model, api_key, base_url })
    }

    pub fn openai(
        alias: impl Into<String>,
        model: impl Into<String>,
        api_key: impl Into<String>,
        base_url: impl Into<String>,
    ) -> Self {
        let alias = alias.into();
        let model = model.into();
        let api_key = api_key.into();
        let base_url = base_url.into();

        Self::OpenAI(OpenAI { alias, model, api_key, base_url })
    }

    pub fn alias(&self) -> &str {
        match self {
            Self::Azure(Azure { alias, .. }) => alias,
            Self::Deepseek(Deepseek { alias, .. }) => alias,
            Self::OpenAI(OpenAI { alias, .. }) => alias,
        }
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
    pub alias: String,
    pub model: String,
    pub api_key: String,
    pub azure_endpoint: String,
    pub api_version: String,
}

impl std::fmt::Debug for Azure {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Azure")
            .field("alias", &self.alias)
            .field("model", &self.model)
            .field("azure_endpoint", &self.azure_endpoint)
            .field("api_version", &self.api_version)
            .finish()
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct Deepseek {
    pub alias: String,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
}

impl std::fmt::Debug for Deepseek {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Deepseek")
            .field("alias", &self.alias)
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish()
    }
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
pub struct OpenAI {
    pub alias: String,
    pub model: String,
    pub api_key: String,
    pub base_url: String,
}

impl std::fmt::Debug for OpenAI {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenAI")
            .field("alias", &self.alias)
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .finish()
    }
}
