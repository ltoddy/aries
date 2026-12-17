use std::io::ErrorKind;

use aries_init::GlobalContext;
use aries_settings::{ModelConfig, Provider, Setting, SettingError, SettingLoader};
use colored::Colorize;
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Input, Select};

use crate::Result;
use crate::error::Error;

pub async fn load_or_setup(gctx: &GlobalContext) -> Result<Setting> {
    let loader = SettingLoader::new(gctx.root_dir());
    let setting = match loader.load().await {
        Ok(setting) => setting,
        Err(SettingError::Io { source, .. }) if source.kind() == ErrorKind::NotFound => {
            Setting::default()
        },
        Err(error) => return Err(Error::setting(error)),
    };

    if setting.has_models() {
        return Ok(setting);
    }

    configure(&loader, setting).await
}

async fn configure(loader: &SettingLoader, mut setting: Setting) -> Result<Setting> {
    let model = prompt_model().map_err(Error::dialog)?;
    setting.add_model(model);
    loader.save(&setting).await.map_err(Error::setting)?;

    let file_path = loader.file_path();
    println!("{}", format!("Configuration saved successfully to {}", file_path.display()).green());
    Ok(setting)
}

fn prompt_model() -> Result<ModelConfig, dialoguer::Error> {
    println!("Welcome to Aries! Let's set up your AI model configuration.");
    let theme = ColorfulTheme::default();

    let choice = Select::with_theme(&theme)
        .with_prompt("provider")
        .items(["deepseek", "openai", "OpenAI-compatible"])
        .default(0)
        .interact()?;
    let (provider, default_url) = match choice {
        0 => (Provider::DeepSeek, Some("https://api.deepseek.com")),
        1 => (Provider::OpenAI, Some("https://api.openai.com/v1")),
        _ => {
            let name = Input::<String>::with_theme(&theme)
                .with_prompt("provider name")
                .allow_empty(false)
                .interact_text()?;
            (Provider::OpenAICompatible(name), None)
        },
    };

    let mut url_input =
        Input::<String>::with_theme(&theme).with_prompt("base url").allow_empty(false);
    if let Some(url) = default_url {
        url_input = url_input.default(url.to_owned());
    }
    let base_url = url_input.interact_text()?;
    let api_key = Input::<String>::with_theme(&theme)
        .with_prompt("api key")
        .allow_empty(false)
        .interact_text()?;
    let model = Input::<String>::with_theme(&theme)
        .with_prompt("model name")
        .allow_empty(false)
        .interact_text()?;

    Ok(ModelConfig::new(provider, model, api_key, base_url, None))
}
