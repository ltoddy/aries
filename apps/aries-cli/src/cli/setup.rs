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
    let (alias, model) = prompt_model().map_err(Error::dialog)?;
    setting.add_model(alias, model);
    loader.save(&setting).await.map_err(Error::setting)?;

    let file_path = loader.file_path();
    println!("{}", format!("Configuration saved successfully to {}", file_path.display()).green());
    Ok(setting)
}

fn prompt_model() -> Result<(String, ModelConfig), dialoguer::Error> {
    println!("Welcome to Aries! Let's set up your AI model configuration.");
    let theme = ColorfulTheme::default();

    let providers: [Provider; 3] = [Provider::Azure, Provider::DeepSeek, Provider::OpenAI];
    let items = providers.iter().map(|p| p.to_string()).collect::<Vec<_>>();
    let provider = &providers
        [Select::with_theme(&theme).with_prompt("provider").items(&items).default(0).interact()?];

    let (alias, model) = match provider {
        Provider::Azure => {
            let azure_endpoint = Input::<String>::with_theme(&theme)
                .with_prompt("azure endpoint")
                .allow_empty(false)
                .default(String::from("https://{your-resource-name}.openai.azure.com"))
                .interact_text()?;

            let api_version = Input::<String>::with_theme(&theme)
                .with_prompt("api version")
                .allow_empty(false)
                .default(String::from("2024-10-21"))
                .interact_text()?;

            let api_key = Input::<String>::with_theme(&theme)
                .with_prompt("api key")
                .allow_empty(false)
                .interact_text()?;

            let model = Input::<String>::with_theme(&theme)
                .with_prompt("model name")
                .allow_empty(false)
                .interact_text()?;

            let alias = Input::<String>::with_theme(&theme)
                .with_prompt("alias")
                .allow_empty(false)
                .interact_text()?;

            (alias, ModelConfig::azure(model, api_key, azure_endpoint, api_version))
        },
        Provider::DeepSeek => {
            let base_url = Input::<String>::with_theme(&theme)
                .with_prompt("base url")
                .allow_empty(false)
                .default(String::from("https://api.deepseek.com"))
                .interact_text()?;

            let api_key = Input::<String>::with_theme(&theme)
                .with_prompt("api key")
                .allow_empty(false)
                .interact_text()?;

            let model = Input::<String>::with_theme(&theme)
                .with_prompt("model name")
                .allow_empty(false)
                .interact_text()?;

            let alias = Input::<String>::with_theme(&theme)
                .with_prompt("alias")
                .allow_empty(false)
                .interact_text()?;

            (alias, ModelConfig::deepseek(model, api_key, base_url))
        },
        Provider::OpenAI => {
            let base_url = Input::<String>::with_theme(&theme)
                .with_prompt("base url")
                .allow_empty(false)
                .default(String::from("https://api.openai.com/v1"))
                .interact_text()?;

            let api_key = Input::<String>::with_theme(&theme)
                .with_prompt("api key")
                .allow_empty(false)
                .interact_text()?;

            let model = Input::<String>::with_theme(&theme)
                .with_prompt("model name")
                .allow_empty(false)
                .interact_text()?;

            let alias = Input::<String>::with_theme(&theme)
                .with_prompt("alias")
                .allow_empty(false)
                .interact_text()?;

            (alias, ModelConfig::openai(model, api_key, base_url))
        },
    };

    Ok((alias, model))
}
