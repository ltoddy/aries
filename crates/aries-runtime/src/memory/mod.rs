mod retriever;
mod store;
#[cfg(test)]
mod tests;

use std::path::Path;

pub use self::retriever::MemoryRetriever;
pub use self::store::{Memory, MemoryFrontmatter, MemoryStore, MemoryType};

pub fn normalized_path(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());

    path.to_string_lossy()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '-' })
        .collect::<String>()
}
