use std::io::ErrorKind;

use aries_init::GlobalContext;
use aries_settings::{Setting, SettingError, SettingLoader};
use colored::Colorize;

use crate::Result;
use crate::cli::model::prompt_model;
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
    println!("Welcome to Aries! Let's set up your AI model configuration.");
    let model = prompt_model().await.map_err(Error::dialog)?;
    setting.add_model(model);
    loader.save(&setting).await.map_err(Error::setting)?;

    let file_path = loader.file_path();
    println!("{}", format!("Configuration saved successfully to {}", file_path.display()).green());
    Ok(setting)
}
