mod error;
mod models;

use std::time::Duration;

use reqwest::redirect::Policy;

pub use self::error::{Error, Result};
pub use self::models::Model;

pub struct OpenAICompatibleClient {
    http_client: reqwest::Client,
    base_url: String,
    api_key: String,
}

impl OpenAICompatibleClient {
    pub fn new(base_url: impl Into<String>, api_key: impl Into<String>) -> Result<Self> {
        let http_client = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .redirect(Policy::none())
            .build()
            .map_err(Error::build_client)?;

        let base_url = base_url.into();
        let api_key = api_key.into();

        Ok(Self { http_client, base_url, api_key })
    }
}
