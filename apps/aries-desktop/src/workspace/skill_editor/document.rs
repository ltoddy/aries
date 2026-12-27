use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use aries_extension::skill::Frontmatter;
use thiserror::Error;

use crate::i18n::workspace as text;
use crate::workspace::files::fs::{copy_to_temporary_file, private_file_options};

#[derive(Debug, Error)]
pub enum EditSkillError {
    #[error("{}: {source}", location.display())]
    Io { location: PathBuf, source: io::Error },
    #[error("{}", text::invalid_skill(location.display(), source))]
    Document { location: PathBuf, source: headmatter::Error },
    #[error("{}", text::empty_skill_fields())]
    EmptyFrontmatter,
    #[error("{}", text::skill_conflict())]
    Conflict,
    #[error("{}", text::skill_readonly())]
    Readonly,
}

impl EditSkillError {
    fn io(location: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io { location: location.into(), source }
    }

    fn document(location: impl Into<PathBuf>, source: headmatter::Error) -> Self {
        Self::Document { location: location.into(), source }
    }

    fn empty_frontmatter() -> Self {
        Self::EmptyFrontmatter
    }

    fn conflict() -> Self {
        Self::Conflict
    }

    fn readonly() -> Self {
        Self::Readonly
    }
}

pub fn load_skill(location: PathBuf) -> Result<(PathBuf, String), EditSkillError> {
    let location =
        fs::canonicalize(&location).map_err(|error| EditSkillError::io(location, error))?;
    let content =
        fs::read_to_string(&location).map_err(|error| EditSkillError::io(&location, error))?;
    Ok((location, content))
}

pub fn save_skill(
    location: impl AsRef<Path>,
    original: impl AsRef<str>,
    content: impl AsRef<str>,
) -> Result<(), EditSkillError> {
    let location = location.as_ref();
    let original = original.as_ref();
    let content = content.as_ref();
    let (frontmatter, _) = headmatter::parse::<Frontmatter>(content)
        .map_err(|error| EditSkillError::document(location, error))?;
    if frontmatter.name.trim().is_empty() || frontmatter.description.trim().is_empty() {
        return Err(EditSkillError::empty_frontmatter());
    }
    let current =
        fs::read_to_string(location).map_err(|error| EditSkillError::io(location, error))?;
    if current != original {
        return Err(EditSkillError::conflict());
    }
    let permissions =
        fs::metadata(location).map_err(|error| EditSkillError::io(location, error))?.permissions();
    if permissions.readonly() {
        return Err(EditSkillError::readonly());
    }
    let temporary = location.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = private_file_options()
        .open(&temporary)
        .map_err(|error| EditSkillError::io(&temporary, error))?;
    let result = (|| {
        copy_to_temporary_file(location, &temporary)
            .map_err(|error| EditSkillError::io(&temporary, error))?;
        #[cfg(not(target_os = "macos"))]
        file.set_permissions(permissions).map_err(|error| EditSkillError::io(&temporary, error))?;
        file.set_len(0).map_err(|error| EditSkillError::io(&temporary, error))?;
        file.write_all(content.as_bytes())
            .map_err(|error| EditSkillError::io(&temporary, error))?;
        file.sync_all().map_err(|error| EditSkillError::io(&temporary, error))?;
        let current =
            fs::read_to_string(location).map_err(|error| EditSkillError::io(location, error))?;
        if current != original {
            return Err(EditSkillError::conflict());
        }
        fs::rename(&temporary, location).map_err(|error| EditSkillError::io(location, error))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}
