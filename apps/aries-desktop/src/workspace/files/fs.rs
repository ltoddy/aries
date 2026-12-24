use std::fs::OpenOptions;
#[cfg(not(target_os = "macos"))]
use std::io;
#[cfg(not(target_os = "macos"))]
use std::path::Path;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(unix))]
mod portable;
#[cfg(unix)]
mod unix;

#[cfg(target_os = "macos")]
pub use self::macos::copy_to_temporary_file;
#[cfg(not(unix))]
pub use self::portable::{open_for_read, path_from_bytes, same_change_time, same_file_identity};
#[cfg(unix)]
use self::unix::set_private_mode;
#[cfg(unix)]
pub use self::unix::{open_for_read, path_from_bytes, same_change_time, same_file_identity};

pub fn private_file_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    set_private_mode(&mut options);
    options
}

#[cfg(not(target_os = "macos"))]
pub fn copy_to_temporary_file(_: impl AsRef<Path>, _: impl AsRef<Path>) -> io::Result<()> {
    Ok(())
}
