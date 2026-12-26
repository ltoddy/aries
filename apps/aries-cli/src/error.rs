use std::error::Error as StdError;
use std::fmt;
use std::path::PathBuf;

use aries_runtime::agent::AriesError;
use aries_runtime::registry::RegistryError;
use aries_settings::SettingError;
use rustyline::error::ReadlineError;

#[derive(Debug)]
pub enum Error {
    Setting(SettingError),
    Registry(RegistryError),
    Prompt(AriesError),
    Readline(ReadlineError),
    Dialog(dialoguer::Error),
    Acp(agent_client_protocol::Error),
    Storage(toasty::Error),
    LoadSetting(SettingError),
    Database { operation: &'static str, root_dir: PathBuf, source: toasty::Error },
    DeleteSessions { session_ids: Vec<String>, source: toasty::Error },
    BashLanguage(tree_sitter::LanguageError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Setting(source) => fmt::Display::fmt(source, f),
            Self::Registry(source) => fmt::Display::fmt(source, f),
            Self::Prompt(source) => fmt::Display::fmt(source, f),
            Self::Readline(source) => fmt::Display::fmt(source, f),
            Self::Dialog(source) => fmt::Display::fmt(source, f),
            Self::Acp(source) => fmt::Display::fmt(source, f),
            Self::Storage(source) => fmt::Display::fmt(source, f),
            Self::LoadSetting(_) => f.write_str(
                "failed to load setting; run `aries` in a terminal to configure a model",
            ),
            Self::Database { operation, root_dir, .. } => {
                write!(f, "{operation} {}", root_dir.display())
            },
            Self::DeleteSessions { session_ids, .. } => {
                write!(f, "failed to delete sessions from local storage: {session_ids:?}")
            },
            Self::BashLanguage(_) => f.write_str("setting tree-sitter bash language"),
        }
    }
}

impl StdError for Error {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::Setting(source) => StdError::source(source),
            Self::Registry(source) => StdError::source(source),
            Self::Prompt(source) => StdError::source(source),
            Self::Readline(source) => StdError::source(source),
            Self::Dialog(source) => StdError::source(source),
            Self::Acp(source) => StdError::source(source),
            Self::Storage(source) => StdError::source(source),
            Self::LoadSetting(source) => Some(source),
            Self::Database { source, .. } | Self::DeleteSessions { source, .. } => Some(source),
            Self::BashLanguage(source) => Some(source),
        }
    }
}

impl Error {
    pub fn setting(source: SettingError) -> Self {
        Self::Setting(source)
    }

    pub fn registry(source: RegistryError) -> Self {
        Self::Registry(source)
    }

    pub fn prompt(source: AriesError) -> Self {
        Self::Prompt(source)
    }

    pub fn readline(source: ReadlineError) -> Self {
        Self::Readline(source)
    }

    pub fn dialog(source: dialoguer::Error) -> Self {
        Self::Dialog(source)
    }

    pub fn acp(source: agent_client_protocol::Error) -> Self {
        Self::Acp(source)
    }

    pub fn storage(source: toasty::Error) -> Self {
        Self::Storage(source)
    }

    pub fn load_setting(source: SettingError) -> Self {
        Self::LoadSetting(source)
    }

    pub fn database(
        operation: &'static str,
        root_dir: impl Into<PathBuf>,
        source: toasty::Error,
    ) -> Self {
        Self::Database { operation, root_dir: root_dir.into(), source }
    }

    pub fn delete_sessions(session_ids: Vec<String>, source: toasty::Error) -> Self {
        Self::DeleteSessions { session_ids, source }
    }

    pub fn bash_language(source: tree_sitter::LanguageError) -> Self {
        Self::BashLanguage(source)
    }
}
