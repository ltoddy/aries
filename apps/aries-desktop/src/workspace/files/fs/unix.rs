use std::ffi::OsStr;
use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

pub fn set_private_mode(options: &mut OpenOptions) {
    options.mode(0o600);
}

pub fn open_for_read(path: impl AsRef<Path>) -> io::Result<File> {
    let path = path.as_ref();
    OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY).open(path)
}

pub fn same_file_identity(first: &Metadata, second: &Metadata) -> bool {
    first.dev() == second.dev() && first.ino() == second.ino()
}

pub fn same_change_time(first: &Metadata, second: &Metadata) -> bool {
    first.ctime() == second.ctime() && first.ctime_nsec() == second.ctime_nsec()
}

pub fn path_from_bytes(bytes: impl AsRef<[u8]>) -> PathBuf {
    let bytes = bytes.as_ref();
    PathBuf::from(OsStr::from_bytes(bytes))
}
