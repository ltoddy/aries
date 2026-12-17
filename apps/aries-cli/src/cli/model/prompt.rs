use aries_apis::{Model, OpenAICompatibleClient};
use aries_settings::{ModelConfig, Provider};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Input, Select};
use itertools::Itertools;

pub async fn prompt_model() -> dialoguer::Result<ModelConfig> {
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
            let name =
                Input::<String>::with_theme(&theme).with_prompt("provider name").interact_text()?;
            (Provider::OpenAICompatible(name), None)
        },
    };

    let mut url_input = Input::<String>::with_theme(&theme).with_prompt("base url");
    if let Some(url) = default_url {
        url_input = url_input.default(url.to_owned());
    }
    let base_url = url_input.interact_text()?;
    let api_key = Input::<String>::with_theme(&theme).with_prompt("api key").interact_text()?;
    let base_url = base_url.trim();
    let api_key = api_key.trim();
    let (id, context_window) = choose_model(&theme, base_url, api_key).await?;
    Ok(ModelConfig::new(provider, id, api_key, base_url, context_window))
}

async fn fetch_models(base_url: &str, api_key: &str) -> aries_apis::Result<Vec<Model>> {
    OpenAICompatibleClient::new(base_url, api_key)?.models().await
}

fn model_choices(models: &[Model]) -> Vec<(&str, Option<u64>)> {
    models
        .iter()
        .map(|model| (model.id.trim(), model.context_window))
        .filter(|(id, _)| !id.is_empty() && !id.chars().any(char::is_control))
        .unique_by(|(id, _)| *id)
        .collect()
}

async fn choose_model(
    theme: &ColorfulTheme,
    base_url: &str,
    api_key: &str,
) -> dialoguer::Result<(String, Option<u64>)> {
    eprintln!("Fetching available models...");
    match fetch_models(base_url, api_key).await {
        Ok(models) => {
            let choices = model_choices(&models);
            if choices.is_empty() {
                eprintln!("The provider returned no models. Enter a model name manually.");
            } else {
                let index = Select::with_theme(theme)
                    .with_prompt("model")
                    .items(choices.iter().map(|(id, _)| id))
                    .item("Enter a model name manually")
                    .default(0)
                    .interact()?;
                if let Some(&(id, context_window)) = choices.get(index) {
                    return Ok((id.to_owned(), context_window));
                }
            }
        },
        Err(aries_apis::Error::HttpStatus(status)) => {
            eprintln!("Could not fetch models (HTTP {status}). Enter a model name manually.");
        },
        Err(_) => {
            eprintln!("Could not fetch models. Check the base URL or enter a model name manually.")
        },
    }
    let id = Input::<String>::with_theme(theme)
        .with_prompt("model name")
        .validate_with(|id: &String| {
            if id.trim().is_empty() { Err("Enter a non-blank model name") } else { Ok(()) }
        })
        .interact_text()?;
    Ok((id.trim().to_owned(), None))
}
