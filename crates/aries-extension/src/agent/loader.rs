use std::path::{Path, PathBuf};

use aries_filesystem::walk;
use futures::{StreamExt, stream};
use itertools::Itertools;

use crate::agent::AgentDefinition;

#[derive(Debug)]
pub struct AgentsLoader {
    roots: Vec<PathBuf>,
}

impl AgentsLoader {
    pub fn new(
        cwd: impl AsRef<Path>,
        home_dir: impl AsRef<Path>,
        root_dir: impl AsRef<Path>,
    ) -> Self {
        let cwd = cwd.as_ref();
        let home_dir = home_dir.as_ref();
        let root_dir = root_dir.as_ref();

        let roots = vec![
            home_dir.join(".agents").join("agents"),
            cwd.join(".agents").join("agents"),
            root_dir.join("agents"),
        ]
        .into_iter()
        .unique()
        .collect::<Vec<_>>();

        Self { roots }
    }

    pub async fn load(&self) -> Vec<AgentDefinition> {
        let Ok(file_paths) = walk::walk_dirs(&self.roots, false, true) else { return vec![] };

        let file_paths = file_paths
            .into_iter()
            .filter(|file_path| file_path.extension().eq(&Some("md".as_ref())))
            .collect::<Vec<_>>();

        let agents = stream::iter(file_paths)
            .filter_map(|file_path| async move { headmatter::read(file_path).await.ok() })
            .map(|document| {
                let (location, frontmatter, body) = document.into_parts();
                AgentDefinition::new(location, frontmatter, body)
            })
            .collect::<Vec<_>>()
            .await;

        agents
            .into_iter()
            .unique_by(|a| a.frontmatter.name.clone())
            .collect::<Vec<AgentDefinition>>()
    }
}
