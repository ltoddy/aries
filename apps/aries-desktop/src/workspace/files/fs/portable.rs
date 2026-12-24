use std::fs::{File, Metadata};
use std::io;
use std::path::{Path, PathBuf};

pub fn open_for_read(path: impl AsRef<Path>) -> io::Result<File> {
    let path = path.as_ref();
    File::open(path)
}

pub fn same_file_identity(first: &Metadata, second: &Metadata) -> bool {
    first.created().is_ok_and(|created| second.created().is_ok_and(|other| created == other))
}

pub fn same_change_time(_: &Metadata, _: &Metadata) -> bool {
    true
}

pub fn path_from_bytes(bytes: impl AsRef<[u8]>) -> PathBuf {
    let bytes = bytes.as_ref();
    PathBuf::from(String::from_utf8_lossy(bytes).as_ref())
}
