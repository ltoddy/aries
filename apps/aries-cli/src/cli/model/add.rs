use aries_init::GlobalContext;
use aries_settings::{ModelConfig, Provider, SettingLoader};
use clap::Parser;
use dialoguer::theme::ColorfulTheme;
use dialoguer::{Input, Select};

use crate::Result;
use crate::cli::model::print_models;
use crate::error::Error;

#[derive(Clone, Debug, Parser)]
#[command(about = "Add a new model configuration")]
pub struct AddModelArgs {}

pub async fn execute(_: AddModelArgs, gctx: GlobalContext) -> Result<()> {
    let loader = SettingLoader::new(gctx.root_dir());
    let mut setting = loader.load().await.map_err(Error::load_setting)?;

    println!("Current models:");
    print_models(&setting);

    let model = prompt_model().map_err(Error::dialog)?;
    if setting.model(&model.provider, &model.model).is_some() {
        println!("model `{}` already exists.", model.unique_key());
        return Ok(());
    }

    setting.add_model(model);
    loader.save(&setting).await.map_err(Error::setting)?;

    println!("model added.");

    Ok(())
}

fn prompt_model() -> Result<ModelConfig, dialoguer::Error> {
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
