use std::path::PathBuf;

use itertools::Itertools;
use rig::extractor::Extractor;
use rig::providers::openai::wire::OpenAiWire;
use rig::{AgentBuilder, Model};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use toasty::Db;
use tracing::info;

use crate::hooks::TokenUsageHook;
use crate::memory::Memory;

const PREAMBLE: &str = include_str!("preamble.md");

const MAX_SELECTED: usize = 5;

#[derive(Clone, Debug, Deserialize, JsonSchema, Serialize)]
pub struct RetrievedMemories {
    pub file_names: Vec<String>,
}

pub struct MemoryRetriever {
    inner: Extractor<RetrievedMemories>,
}

impl MemoryRetriever {
    pub fn new(model: Model<OpenAiWire>, cwd: impl Into<PathBuf>, db: Db) -> Self {
        let provider = model.name();
        let token_usage_hook =
            TokenUsageHook::new(cwd, provider, model.id().unwrap_or_default(), db);

        let inner = AgentBuilder::new(model)
            .add_hook(token_usage_hook)
            .extractor::<RetrievedMemories>()
            .append_preamble(PREAMBLE)
            .retries(2);

        Self { inner }
    }

    pub async fn retrieve(
        &self,
        query: impl AsRef<str>,
        memories: impl AsRef<[Memory]>,
    ) -> Vec<String> {
        let memories = memories.as_ref();
        if memories.is_empty() {
            return vec![];
        }

        let query = query.as_ref();
        let manifest = memories.iter().map(Memory::to_retriever_line).join("\n");
        let prompt =
            ["<memories>", &manifest, "</memories>", "\n", "<query>", query, "</query>"].join("\n");

        let retrieved = match self.inner.extract(&prompt).await {
            Ok(res) => res.output.file_names,
            Err(err) => {
                info!("failed to retrieve relevant memories: {err}");
                return vec![];
            },
        };

        retrieved
            .into_iter()
            .filter(|name| memories.iter().any(|m| &m.file_name == name))
            .take(MAX_SELECTED)
            .collect()
    }
}
