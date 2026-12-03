use aries_init::GlobalContext;
use aries_settings::SettingLoader;
use clap::Parser;

use crate::cli::model::print_models;

#[derive(Clone, Debug, Parser)]
#[command(about = "List all configured models")]
pub struct ListModelArgs {}

pub async fn execute(_: ListModelArgs, gctx: GlobalContext) -> crate::Result<()> {
    let loader = SettingLoader::new(gctx.root_dir());
    let setting = match loader.load().await {
        Ok(setting) => setting,
        Err(error) => {
            eprintln!("Error: {error}");
            return Ok(());
        },
    };

    if setting.models().next().is_none() {
        println!("No models configured yet.");
    } else {
        print_models(&setting);
    }
    Ok(())
}
