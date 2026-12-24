use std::fs::Metadata;
use std::os::windows::fs::MetadataExt;
use std::path::Path;

use crate::i18n::tools as text;

pub fn same_entry_identity(left: &Metadata, right: &Metadata) -> bool {
    left.creation_time() == right.creation_time()
        && left.file_attributes() == right.file_attributes()
}

pub fn has_dot_suffix(path: impl AsRef<Path>) -> bool {
    let path = path.as_ref();
    path.as_os_str()
        .as_encoded_bytes()
        .rsplit(|byte| *byte == b'\\' || *byte == b'/')
        .next()
        .is_some_and(|name| name == b"." || name == b"..")
}

pub fn basename_error(name: impl AsRef<str>) -> Option<&'static str> {
    let name = name.as_ref();
    if name.contains(['<', '>', ':', '"', '|', '?', '*'])
        || name.chars().any(|ch| ch < ' ')
        || name.ends_with(['.', ' '])
    {
        return Some(text::name_windows_invalid());
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let device = stem.strip_prefix("COM").or_else(|| stem.strip_prefix("LPT"));
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CLOCK$" | "CONIN$" | "CONOUT$")
        || device.is_some_and(|number| {
            matches!(number, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³")
        })
    {
        return Some(text::name_windows_reserved());
    }
    None
}
