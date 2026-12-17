use aries_init::GlobalContext;
use aries_settings::SettingLoader;
use clap::Parser;

use crate::Result;
use crate::cli::model::{print_models, prompt_model};
use crate::error::Error;

#[derive(Clone, Debug, Parser)]
#[command(about = "Add a new model configuration")]
pub struct AddModelArgs {}

pub async fn execute(_: AddModelArgs, gctx: GlobalContext) -> Result<()> {
    let loader = SettingLoader::new(gctx.root_dir());
    let mut setting = loader.load().await.map_err(Error::load_setting)?;

    println!("Current models:");
    print_models(&setting);

    let model = prompt_model().await.map_err(Error::dialog)?;
    if setting.model(&model.provider, &model.model).is_some() {
        println!("model `{}` already exists.", model.unique_key());
        return Ok(());
    }

    setting.add_model(model);
    loader.save(&setting).await.map_err(Error::setting)?;

    println!("model added.");

    Ok(())
}
