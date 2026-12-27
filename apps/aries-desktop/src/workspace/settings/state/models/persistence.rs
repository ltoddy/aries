use std::sync::Arc;

use aries_settings::{ModelConfig, Provider, Setting, SettingError, SettingLoader};
use tokio::sync::Mutex;

use crate::i18n::settings as text;
use crate::workspace::settings::load_shared_setting;
use crate::workspace::settings::state::models::ModelFeedback;

pub enum ModelChange {
    Save { original: Option<Arc<ModelConfig>>, config: ModelConfig },
    SetDefault(Provider, String),
    Delete { expected: ModelConfig, warned_last: bool },
}

impl ModelChange {
    pub fn save(original: Option<Arc<ModelConfig>>, config: ModelConfig) -> Self {
        Self::Save { original, config }
    }

    pub fn set_default(provider: Provider, model: String) -> Self {
        Self::SetDefault(provider, model)
    }

    pub fn delete(expected: ModelConfig, warned_last: bool) -> Self {
        Self::Delete { expected, warned_last }
    }

    fn apply(self, setting: &mut Setting) -> ModelFeedback {
        match self {
            Self::Save { original, config } => {
                let original_key = original.as_deref().map(ModelConfig::key);
                let (provider, model) = config.key();
                if original_key != Some((provider, model))
                    && setting.model(provider, model).is_some()
                {
                    return Err(text::duplicate_model);
                }
                if let Some(expected) = original.as_deref() {
                    ensure_unchanged(setting, expected)?;
                }
                let renamed = original_key.filter(|key| *key != config.key());
                let default = (renamed.is_some() && setting.active_key() == renamed)
                    .then(|| (provider.clone(), model.to_owned()));
                if let Some((provider, model)) = renamed {
                    setting.remove_model(provider, model);
                }
                setting.add_model(config);
                if let Some((provider, model)) = default {
                    setting
                        .activate(&provider, &model)
                        .map_err(|_| text::default_not_preserved as text::Message)?;
                }
                Ok(text::model_saved)
            },
            Self::SetDefault(provider, model) => {
                setting
                    .activate(&provider, &model)
                    .map_err(|_| text::model_gone as text::Message)?;
                Ok(text::default_changed)
            },
            Self::Delete { expected, warned_last } => {
                ensure_unchanged(setting, &expected)?;
                if setting.models().len() == 1 && !warned_last {
                    return Err(text::confirm_last_again);
                }
                setting.remove_model(&expected.provider, &expected.model);
                Ok(text::model_deleted)
            },
        }
    }
}

fn ensure_unchanged(setting: &Setting, expected: &ModelConfig) -> Result<(), text::Message> {
    let current = setting
        .model(&expected.provider, &expected.model)
        .ok_or(text::model_removed as text::Message)?;
    if current.api_key != expected.api_key || current.base_url != expected.base_url {
        return Err(text::model_modified);
    }
    Ok(())
}

pub async fn load_setting(loader: &SettingLoader) -> Result<Setting, text::Message> {
    load_shared_setting(loader).await.map_err(|error| match error {
        SettingError::JsonParse { .. } => text::invalid_model_file as text::Message,
        _ => text::model_read_failed as text::Message,
    })
}

pub async fn persist_model_change(
    loader: &Mutex<SettingLoader>,
    change: ModelChange,
) -> Result<(Setting, ModelFeedback), text::Message> {
    let loader = loader.lock().await;
    let mut setting = load_setting(&loader).await?;
    let feedback = change.apply(&mut setting);
    if feedback.is_ok() {
        loader.save(&setting).await.map_err(|_| text::model_write_failed as text::Message)?;
    }
    Ok((setting, feedback))
}
