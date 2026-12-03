use aries_init::GlobalContext;
use aries_settings::SettingLoader;
use clap::Parser;
use dialoguer::Select;
use dialoguer::theme::ColorfulTheme;

use crate::Result;
use crate::error::Error;

#[derive(Clone, Debug, Parser)]
#[command(about = "Set the default model")]
pub struct DefaultModelArgs {}

pub async fn execute(_: DefaultModelArgs, gctx: GlobalContext) -> Result<()> {
    let loader = SettingLoader::new(gctx.root_dir());
    let mut setting = loader.load().await.map_err(Error::load_setting)?;

    let models: Vec<_> = setting.models().collect();
    if models.is_empty() {
        println!("No models configured yet.");
        return Ok(());
    }

    let theme = ColorfulTheme::default();
    let index = Select::with_theme(&theme)
        .with_prompt("model")
        .items(models.iter().map(|model| model.unique_key()))
        .default(0)
        .interact()
        .map_err(Error::dialog)?;
    let selected = models[index];
    let provider = selected.provider.clone();
    let model = selected.model.clone();
    let active = setting.activate(&provider, &model).map_err(Error::setting)?;
    loader.save(&setting).await.map_err(Error::setting)?;
    println!("Model `{}` set as the default.", active.unique_key());

    Ok(())
}
