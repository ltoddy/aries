use std::path::{Path, PathBuf};
use std::{fs, io};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::i18n::{Language, conversation, settings as text};
use crate::workspace::settings::typography::BASE_FONT_SIZE;

pub const PET_SIZE_DEFAULT: u32 = 100;
pub const PET_SIZE_MIN: u32 = 50;
pub const PET_SIZE_MAX: u32 = 150;
pub const PET_SIZE_STEP: u32 = 10;

#[derive(Debug, Error)]
pub enum ValidatePreferencesError {
    #[error("{}", text::invalid_font_size(size))]
    FontSize { size: f32 },
    #[error("{}", text::empty_font_family())]
    FontFamily,
    #[error("{}", text::invalid_pet_size(PET_SIZE_MIN, PET_SIZE_MAX, size))]
    PetSize { size: u32 },
}

impl ValidatePreferencesError {
    pub fn font_size(size: f32) -> Self {
        Self::FontSize { size }
    }

    pub fn font_family() -> Self {
        Self::FontFamily
    }

    pub fn pet_size(size: u32) -> Self {
        Self::PetSize { size }
    }
}

#[derive(Debug, Error)]
pub enum LoadPreferencesError {
    #[error("{}", text::read_settings_failed(path.display()))]
    Read { path: PathBuf, source: io::Error },
    #[error("{}", text::parse_settings_failed(path.display()))]
    Parse { path: PathBuf, source: serde_json::Error },
    #[error("{}", text::invalid_settings_file(path.display()))]
    Validation { path: PathBuf, source: ValidatePreferencesError },
}

impl LoadPreferencesError {
    fn is_missing(&self) -> bool {
        matches!(self, Self::Read { source, .. } if source.kind() == io::ErrorKind::NotFound)
    }

    pub fn read(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Read { path: path.into(), source }
    }

    pub fn parse(path: impl Into<PathBuf>, source: serde_json::Error) -> Self {
        Self::Parse { path: path.into(), source }
    }

    pub fn validation(path: impl Into<PathBuf>, source: ValidatePreferencesError) -> Self {
        Self::Validation { path: path.into(), source }
    }
}

#[derive(Debug, Error)]
pub enum SavePreferencesError {
    #[error("{}", text::serialize_failed(path.display()))]
    Serialize { path: PathBuf, source: serde_json::Error },
    #[error("{}", text::create_directory_failed(path.display()))]
    CreateDirectory { path: PathBuf, source: io::Error },
    #[error("{}", text::write_temp_failed(path.display()))]
    Write { path: PathBuf, source: io::Error },
    #[error("{}", text::replace_settings_failed(temporary.display(), path.display()))]
    Rename { temporary: PathBuf, path: PathBuf, source: io::Error },
}

impl SavePreferencesError {
    pub fn serialize(path: impl Into<PathBuf>, source: serde_json::Error) -> Self {
        Self::Serialize { path: path.into(), source }
    }

    pub fn create_directory(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::CreateDirectory { path: path.into(), source }
    }

    pub fn write(path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Write { path: path.into(), source }
    }

    pub fn rename(
        temporary: impl Into<PathBuf>,
        path: impl Into<PathBuf>,
        source: io::Error,
    ) -> Self {
        Self::Rename { temporary: temporary.into(), path: path.into(), source }
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ChatWidth {
    Comfortable,
    #[default]
    Wide,
    Full,
}

impl ChatWidth {
    pub fn options() -> [(Self, &'static str); 3] {
        [
            (Self::Comfortable, conversation::comfortable()),
            (Self::Wide, conversation::wide()),
            (Self::Full, conversation::full_width()),
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SendKey {
    #[default]
    Enter,
    CommandEnter,
}

impl SendKey {
    pub fn send_label(self) -> &'static str {
        match self {
            Self::Enter => "Enter",
            Self::CommandEnter => {
                if cfg!(target_os = "macos") {
                    "Command + Enter"
                } else {
                    "Ctrl + Enter"
                }
            },
        }
    }

    pub fn newline_label(self) -> &'static str {
        match self {
            Self::Enter => Self::CommandEnter.send_label(),
            Self::CommandEnter => "Enter",
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq)]
#[serde(default)]
pub struct Preferences {
    language: Language,
    appearance: AppearanceSettings,
    send_key: SendKey,
    pet: PetSettings,
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
struct AppearanceSettings {
    theme: Appearance,
    chat_width: ChatWidth,
    font_family: Option<String>,
    font_size: f32,
}

impl Default for AppearanceSettings {
    fn default() -> Self {
        Self {
            theme: Appearance::System,
            chat_width: ChatWidth::default(),
            font_family: None,
            font_size: BASE_FONT_SIZE,
        }
    }
}

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq)]
#[serde(default)]
struct PetSettings {
    size: u32,
    visible: bool,
}

impl Default for PetSettings {
    fn default() -> Self {
        Self { size: PET_SIZE_DEFAULT, visible: true }
    }
}

pub type LoadedPreferences = (Preferences, Option<LoadPreferencesError>);

impl Preferences {
    pub const FILE_NAME: &'static str = "desktop-settings.json";

    pub fn language(&self) -> Language {
        self.language
    }

    pub fn set_language(&mut self, language: Language) {
        self.language = language;
    }

    pub fn send_key(&self) -> SendKey {
        self.send_key
    }

    pub fn set_send_key(&mut self, send_key: SendKey) {
        self.send_key = send_key;
    }

    pub fn appearance(&self) -> Appearance {
        self.appearance.theme
    }

    pub fn set_appearance(&mut self, appearance: Appearance) {
        self.appearance.theme = appearance;
    }

    pub fn chat_width(&self) -> ChatWidth {
        self.appearance.chat_width
    }

    pub fn set_chat_width(&mut self, width: ChatWidth) {
        self.appearance.chat_width = width;
    }

    pub fn font_family(&self) -> Option<&str> {
        self.appearance.font_family.as_deref()
    }

    pub fn set_font_family(&mut self, family: Option<String>) {
        self.appearance.font_family = family;
    }

    pub fn font_size(&self) -> f32 {
        self.appearance.font_size
    }

    pub fn set_font_size(&mut self, size: f32) {
        self.appearance.font_size = size.clamp(12.0, 24.0);
    }

    pub fn pet_size(&self) -> u32 {
        self.pet.size
    }

    pub fn set_pet_size(&mut self, size: u32) {
        self.pet.size = size.clamp(PET_SIZE_MIN, PET_SIZE_MAX);
    }

    pub fn pet_scale(&self) -> f32 {
        self.pet.size as f32 / PET_SIZE_DEFAULT as f32
    }

    pub fn pet_visible(&self) -> bool {
        self.pet.visible
    }

    pub fn set_pet_visible(&mut self, visible: bool) {
        self.pet.visible = visible;
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, LoadPreferencesError> {
        let path = path.as_ref();
        let text =
            fs::read_to_string(path).map_err(|source| LoadPreferencesError::read(path, source))?;
        let settings: Self = serde_json::from_str(&text)
            .map_err(|source| LoadPreferencesError::parse(path, source))?;
        settings.validate().map_err(|source| LoadPreferencesError::validation(path, source))?;
        Ok(settings)
    }

    fn validate(&self) -> Result<(), ValidatePreferencesError> {
        let size = self.font_size();
        if !size.is_finite() || !(12.0..=24.0).contains(&size) {
            return Err(ValidatePreferencesError::font_size(size));
        }
        if self.font_family().is_some_and(|family| family.trim().is_empty()) {
            return Err(ValidatePreferencesError::font_family());
        }
        if !(PET_SIZE_MIN..=PET_SIZE_MAX).contains(&self.pet_size()) {
            return Err(ValidatePreferencesError::pet_size(self.pet_size()));
        }
        Ok(())
    }

    pub fn load_or_default(path: impl AsRef<Path>) -> LoadedPreferences {
        match Self::load(path) {
            Ok(settings) => (settings, None),
            Err(error) if error.is_missing() => (Self::default(), None),
            Err(error) => (Self::default(), Some(error)),
        }
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), SavePreferencesError> {
        let path = path.as_ref();
        let text = serde_json::to_string_pretty(self)
            .map_err(|source| SavePreferencesError::serialize(path, source))?;
        if let Some(parent) = path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
            fs::create_dir_all(parent)
                .map_err(|source| SavePreferencesError::create_directory(parent, source))?;
        }
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        if let Err(source) = fs::write(&temporary, text) {
            let _ = fs::remove_file(&temporary);
            return Err(SavePreferencesError::write(temporary, source));
        }
        fs::rename(&temporary, path).map_err(|source| {
            let _ = fs::remove_file(&temporary);
            SavePreferencesError::rename(temporary, path, source)
        })
    }
}
