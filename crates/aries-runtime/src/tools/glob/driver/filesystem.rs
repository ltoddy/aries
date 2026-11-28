use std::path::Path;

pub fn is_existing_directory(path: &Path) -> bool {
    path.is_dir()
}

pub fn strip_current_dir(path: &Path) -> &Path {
    path.strip_prefix(".").unwrap_or(path)
}

pub fn starts_with_dash(path: &Path) -> bool {
    path.as_os_str().as_encoded_bytes().first() == Some(&b'-')
}
