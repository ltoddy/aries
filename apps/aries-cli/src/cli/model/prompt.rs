use aries_apis::{Model, OpenAICompatibleClient};
use aries_settings::{Effort, ModelConfig, Provider};
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Input, Select};
use itertools::Itertools;

pub async fn prompt_model() -> dialoguer::Result<ModelConfig> {
    let theme = ColorfulTheme::default();
    let choice = Select::with_theme(&theme)
        .with_prompt("provider")
        .items([
            Provider::DeepSeek.as_str(),
            Provider::OpenRouter.as_str(),
            Provider::OpenAI.as_str(),
            Provider::OpenAICompatible(String::new()).as_str(),
        ])
        .default(0)
        .interact()?;
    let (provider, default_url) = match choice {
        0 => (Provider::DeepSeek, Provider::DeepSeek.default_base_url()),
        1 => (Provider::OpenRouter, Provider::OpenRouter.default_base_url()),
        2 => (Provider::OpenAI, Provider::OpenAI.default_base_url()),
        _ => {
            let name =
                Input::<String>::with_theme(&theme).with_prompt("provider name").interact_text()?;
            (
                Provider::OpenAICompatible(name),
                Provider::OpenAICompatible(String::new()).default_base_url(),
            )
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
    let (id, context_window, effort) = choose_model(&theme, base_url, api_key).await?;
    let effort = effort.unwrap_or_default();
    Ok(ModelConfig::new(provider, id, api_key, base_url, context_window, effort))
}

async fn fetch_models(base_url: &str, api_key: &str) -> aries_apis::Result<Vec<Model>> {
    OpenAICompatibleClient::new(base_url, api_key)?.models().await
}

fn model_choices(models: &[Model]) -> Vec<(&str, &Model)> {
    models
        .iter()
        .map(|model| (model.id.trim(), model))
        .filter(|(id, _)| !id.is_empty() && !id.chars().any(char::is_control))
        .unique_by(|(id, _)| *id)
        .collect()
}

async fn choose_model(
    theme: &ColorfulTheme,
    base_url: impl AsRef<str>,
    api_key: impl AsRef<str>,
) -> dialoguer::Result<(String, Option<u64>, Option<Effort>)> {
    let base_url = base_url.as_ref();
    let api_key = api_key.as_ref();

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
                if let Some(&(id, model)) = choices.get(index) {
                    let effort = model.effort.as_ref().map(|effort| {
                        Effort::new(effort.supported_levels.clone(), effort.default_level.clone())
                    });
                    return Ok((id.to_owned(), model.context_window(), effort));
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
    Ok((id.trim().to_owned(), None, None))
}
