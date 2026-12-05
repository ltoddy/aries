use gpui_kit::{App, component};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub enum Language {
    #[serde(rename = "en")]
    English,
    #[default]
    #[serde(rename = "zh-CN", other)]
    Chinese,
}

impl Language {
    pub fn current() -> Self {
        match &*component::locale() {
            "en" => Self::English,
            _ => Self::Chinese,
        }
    }

    pub fn activate(self) {
        component::set_locale(match self {
            Self::Chinese => "zh-CN",
            Self::English => "en",
        });
    }
}

pub fn apply(language: Language, cx: &mut App) {
    language.activate();
    #[cfg(target_os = "macos")]
    crate::startup::install_menu(cx);
    cx.refresh_windows();
}

macro_rules! messages {
    ($($(#[$attr:meta])* $key:ident $(($($arg:ident),+))? : ($zh:literal, $en:literal)),+ $(,)?) => {
        $( $(#[$attr])* messages!(@entry $key $(($($arg),+))? : $zh, $en); )+
    };
    (@entry $key:ident : $zh:literal, $en:literal) => {
        pub fn $key() -> &'static str {
            match $crate::i18n::Language::current() {
                $crate::i18n::Language::Chinese => $zh,
                $crate::i18n::Language::English => $en,
            }
        }
    };
    (@entry $key:ident ($($arg:ident),+) : $zh:literal, $en:literal) => {
        pub fn $key($($arg: impl std::fmt::Display),+) -> String {
            match $crate::i18n::Language::current() {
                $crate::i18n::Language::Chinese => format!($zh, $($arg = $arg),+),
                $crate::i18n::Language::English => format!($en, $($arg = $arg),+),
            }
        }
    };
}

pub mod app;
pub mod conversation;
pub mod session;
pub mod settings;
pub mod tools;
pub mod workspace;
