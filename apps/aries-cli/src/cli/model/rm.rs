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

    let aliases = setting.aliases();
    if aliases.is_empty() {
        println!("No models configured yet.");
        return Ok(());
    }

    println!("Current models:");
    print_models(&setting);

    let theme = ColorfulTheme::default();
    let alias = &aliases[Select::with_theme(&theme)
        .with_prompt("alias")
        .items(&aliases)
        .default(0)
        .interact()
        .map_err(Error::dialog)?];

    if setting.active_alias() == Some(alias.as_str()) {
        println!(
            "model `{alias}` is currently active and cannot be removed; only inactive models can be removed."
        );
        return Ok(());
    }

    if setting.remove_model(alias).is_none() {
        println!("no model found with alias `{alias}`.");
        return Ok(());
    }

    loader.save(&setting).await.map_err(Error::setting)?;

    println!("model `{alias}` removed.");
    Ok(())
}
