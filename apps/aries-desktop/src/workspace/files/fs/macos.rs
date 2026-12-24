use std::path::Path;
use std::{fs, io};

pub fn copy_to_temporary_file(
    location: impl AsRef<Path>,
    temporary: impl AsRef<Path>,
) -> io::Result<()> {
    let location = location.as_ref();
    let temporary = temporary.as_ref();
    fs::copy(location, temporary).map(|_| ())
}
