use std::io::ErrorKind;

use aries_settings::{Setting, SettingError, SettingLoader};

pub mod palette;
mod preferences;
mod state;
pub mod typography;
mod ui;
pub use self::preferences::{Appearance, ChatWidth, LoadedPreferences, Preferences, SendKey};
pub use self::state::SettingsState;
pub use self::ui::SettingsButton;

pub async fn load_shared_setting(loader: &SettingLoader) -> Result<Setting, SettingError> {
    match loader.load().await {
        Err(SettingError::Io { source, .. }) if source.kind() == ErrorKind::NotFound => {
            Ok(Setting::default())
        },
        result => result,
    }
}
