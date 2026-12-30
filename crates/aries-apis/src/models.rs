use serde::Deserialize;
use url::Url;

use crate::{Error, OpenAICompatibleClient, Result};

impl OpenAICompatibleClient {
    pub async fn models(&self) -> Result<Vec<Model>> {
        let base_url = Url::parse(&self.base_url).map_err(Error::parse_base_url)?;
        let mut url = base_url.clone();
        url.path_segments_mut()
            .map_err(|_| Error::not_a_base_url(base_url))?
            .pop_if_empty()
            .push("models");

        let response = self
            .http_client
            .get(url)
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(Error::request_models)?;
        let status = response.status();
        if !status.is_success() {
            return Err(Error::http_status(status));
        }

        let body = response.json::<ListModels>().await.map_err(Error::decode_models)?;
        Ok(body.data)
    }
}

#[derive(Debug, Deserialize)]
pub struct ListModels {
    // pub object: String,
    pub data: Vec<Model>,
}

#[derive(Debug, Deserialize)]
pub struct Model {
    pub id: String,
    // 有些供应商使用的字段是 context_window 有些是 context_length
    // DeepSeek 是 context_window
    // OpenRouter 是 context_length
    context_window: Option<u64>,
    context_length: Option<u64>,
    pub max_output_tokens: Option<u64>,
    pub effort: Option<Effort>,
}

impl Model {
    pub fn context_window(&self) -> Option<u64> {
        self.context_window.or(self.context_length)
    }
}

#[derive(Debug, Deserialize)]
pub struct Effort {
    pub supported_levels: Vec<String>,
    pub default_level: String,
}
