use aries_init::GlobalContext;
use aries_settings::SettingLoader;
use clap::Parser;
use dialoguer::Select;
use dialoguer::theme::ColorfulTheme;

use crate::Result;
use crate::cli::model::print_models;
use crate::error::Error;

#[derive(Clone, Debug, Parser)]
#[command(about = "Remove a model configuration")]
pub struct RmModelArgs {}

pub async fn execute(_: RmModelArgs, gctx: GlobalContext) -> Result<()> {
    let loader = SettingLoader::new(gctx.root_dir());
    let mut setting = loader.load().await.map_err(Error::load_setting)?;

    let models: Vec<_> = setting.models().collect();
    if models.is_empty() {
        println!("No models configured yet.");
        return Ok(());
    }

    println!("Current models:");
    print_models(&setting);

    let theme = ColorfulTheme::default();
    let index = Select::with_theme(&theme)
        .with_prompt("model")
        .items(models.iter().map(|model| model.unique_key()))
        .default(0)
        .interact()
        .map_err(Error::dialog)?;
    let selected = models[index];
    let key = selected.unique_key();

    if setting.active_key() == Some(selected.key()) {
        println!(
            "model `{key}` is currently active and cannot be removed; only inactive models can be removed."
        );
        return Ok(());
    }

    let provider = selected.provider.clone();
    let model = selected.model.clone();
    if setting.remove_model(&provider, model).is_none() {
        println!("no model found with key `{key}`.");
        return Ok(());
    }

    loader.save(&setting).await.map_err(Error::setting)?;

    println!("model `{key}` removed.");
    Ok(())
}
