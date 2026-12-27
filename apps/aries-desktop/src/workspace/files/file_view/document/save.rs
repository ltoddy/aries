use std::fs;
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use gpui_kit::SharedString;

use crate::i18n::tools as text;
use crate::workspace::files::file_view::document::{
    FileDocument, SaveFileError, open_regular_file,
};
use crate::workspace::files::fs::{
    copy_to_temporary_file, private_file_options, same_change_time, same_file_identity,
};

static TEMPORARY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn same_file_version(first: &fs::Metadata, second: &fs::Metadata) -> bool {
    if !same_file_identity(first, second)
        || first.len() != second.len()
        || first.modified().ok() != second.modified().ok()
    {
        return false;
    }
    same_change_time(first, second)
}

fn check_original(path: impl AsRef<Path>, original: &[u8]) -> Result<fs::Metadata, SaveFileError> {
    let path = path.as_ref();
    let file = open_regular_file(path).map_err(SaveFileError::read)?;
    let before = file.metadata().map_err(|error| SaveFileError::io(path, error))?;
    if before.len() != original.len() as u64 {
        return Err(SaveFileError::conflict());
    }
    let mut bytes = Vec::with_capacity(original.len());
    (&file)
        .take(original.len() as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| SaveFileError::io(path, error))?;
    let after = file.metadata().map_err(|error| SaveFileError::io(path, error))?;
    let current = fs::symlink_metadata(path).map_err(|error| SaveFileError::io(path, error))?;
    if bytes != original
        || !current.is_file()
        || !same_file_version(&before, &after)
        || !same_file_version(&after, &current)
    {
        return Err(SaveFileError::conflict());
    }
    Ok(current)
}

fn create_temporary(location: impl AsRef<Path>) -> Result<(PathBuf, fs::File), SaveFileError> {
    let location = location.as_ref();
    let options = private_file_options();
    for _ in 0..16 {
        let sequence = TEMPORARY_SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let name = format!(".aries-save-{}-{sequence}.tmp", std::process::id());
        let temporary = location.with_file_name(name);
        match options.open(&temporary) {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(SaveFileError::io(temporary, error)),
        }
    }
    Err(SaveFileError::io(
        location,
        io::Error::new(io::ErrorKind::AlreadyExists, text::temp_file_failed()),
    ))
}

pub fn save_document(
    path: impl AsRef<Path>,
    document: &FileDocument,
    content: SharedString,
) -> Result<FileDocument, SaveFileError> {
    let path = path.as_ref();
    let location = fs::canonicalize(path).map_err(|error| SaveFileError::io(path, error))?;
    let metadata = check_original(&location, &document.original)?;
    if !same_file_identity(&document.metadata, &metadata) {
        return Err(SaveFileError::conflict());
    }
    if metadata.permissions().readonly() {
        return Err(SaveFileError::readonly());
    }
    let bytes = document.encode(content.as_str());
    let mut saved = FileDocument::new_with_bom(metadata.clone(), bytes, document.bom)
        .map_err(SaveFileError::read)?;
    saved.content = content;
    let (temporary, mut file) = create_temporary(&location)?;
    let result = (|| {
        copy_to_temporary_file(&location, &temporary)
            .map_err(|error| SaveFileError::io(&temporary, error))?;
        file.set_len(0).map_err(|error| SaveFileError::io(&temporary, error))?;
        file.write_all(&saved.original).map_err(|error| SaveFileError::io(&temporary, error))?;
        file.set_permissions(metadata.permissions())
            .map_err(|error| SaveFileError::io(&temporary, error))?;
        file.sync_all().map_err(|error| SaveFileError::io(&temporary, error))?;
        let saved_metadata =
            file.metadata().map_err(|error| SaveFileError::io(&temporary, error))?;
        drop(file);
        let current = check_original(&location, &document.original)?;
        if !same_file_version(&metadata, &current)
            || fs::canonicalize(path).map_err(|error| SaveFileError::io(path, error))? != location
        {
            return Err(SaveFileError::conflict());
        }
        fs::rename(&temporary, &location).map_err(|error| SaveFileError::io(&location, error))?;
        Ok(saved_metadata)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    saved.metadata = result?;
    Ok(saved)
}
