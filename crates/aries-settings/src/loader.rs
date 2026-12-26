use std::path::{Path, PathBuf};

use crate::error::SettingError;
use crate::setting::Setting;

#[derive(Clone, Debug)]
pub struct SettingLoader {
    file_path: PathBuf,
}

impl SettingLoader {
    const FILENAME: &str = "settings.json";

    pub fn new(root_dir: impl AsRef<Path>) -> Self {
        let root_dir = root_dir.as_ref();
        let file_path = root_dir.join(Self::FILENAME);

        Self { file_path }
    }

    pub async fn load(&self) -> Result<Setting, SettingError> {
        let file_path = &self.file_path;

        let content = tokio::fs::read_to_string(file_path)
            .await
            .map_err(|source| SettingError::io(file_path, source))?;

        let setting = serde_json::from_str(&content)
            .map_err(|source| SettingError::json_parse(file_path, source))?;

        Ok(setting)
    }

    pub async fn save(&self, s: &Setting) -> Result<(), SettingError> {
        let file_path = &self.file_path;

        let content = serde_json::to_string_pretty(s).map_err(SettingError::json_serialize)?;

        tokio::fs::write(file_path, &content)
            .await
            .map_err(|source| SettingError::io(file_path, source))?;
        Ok(())
    }

    pub fn file_path(&self) -> &Path {
        &self.file_path
    }
}
