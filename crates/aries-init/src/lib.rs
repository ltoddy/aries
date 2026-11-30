pub mod agents;
pub mod global;
pub mod setting;

use std::path::Path;

pub use crate::global::GlobalContext;
pub use crate::setting::{ModelConfig, Provider, Setting, SettingError, SettingLoader};

pub async fn init(root_dir: impl AsRef<Path>) {
    let root_dir = root_dir.as_ref();

    let mut db = aries_persistence::connect(root_dir)
        .await
        .expect("Unable to connect to local aries database");
    let _ = aries_persistence::migrate(&mut db).await;

    const EXPLORE: &str = include_str!("agents/explore.md");
    const BUILD: &str = include_str!("agents/build.md");

    let agents_dir = root_dir.join("agents");
    tokio::fs::create_dir_all(&agents_dir).await.expect("Unable to create agents directory");

    tokio::try_join!(
        tokio::fs::write(agents_dir.join("build.md"), BUILD),
        tokio::fs::write(agents_dir.join("explore.md"), EXPLORE),
    )
    .expect("Unable to write build.md, explore.md");
}
