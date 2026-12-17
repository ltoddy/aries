use std::collections::HashSet;
use std::time::Duration;

use reqwest::redirect::Policy;
use reqwest::{Client, StatusCode};
use serde::Deserialize;
use thiserror::Error;
use url::Url;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_RESPONSE_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, Error, PartialEq)]
pub enum DiscoveryError {
    #[error("invalid model endpoint")]
    InvalidEndpoint,
    #[error("model endpoint denied access")]
    Unauthorized,
    #[error("model request timed out")]
    Timeout,
    #[error("model request failed")]
    RequestFailed,
    #[error("model endpoint returned HTTP {0}")]
    HttpStatus(u16),
    #[error("invalid model list response")]
    InvalidResponse,
}

impl DiscoveryError {
    fn invalid_endpoint() -> Self {
        Self::InvalidEndpoint
    }

    fn from_status(status: StatusCode) -> Self {
        match status {
            StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Self::Unauthorized,
            _ => Self::HttpStatus(status.as_u16()),
        }
    }

    fn from_request(error: reqwest::Error) -> Self {
        if error.is_timeout() { Self::Timeout } else { Self::RequestFailed }
    }

    fn invalid_response() -> Self {
        Self::InvalidResponse
    }
}

#[derive(Deserialize)]
struct ModelList {
    data: Vec<Model>,
}

#[derive(Deserialize)]
pub struct Model {
    pub id: String,
    pub context_window: Option<u64>,
}

fn models_url(endpoint: &str) -> Result<Url, DiscoveryError> {
    let mut url = Url::parse(endpoint.trim()).map_err(|_| DiscoveryError::invalid_endpoint())?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.has_host()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(DiscoveryError::invalid_endpoint());
    }
    url.set_path(&format!("{}/models", url.path().trim_end_matches('/')));
    url.set_fragment(None);
    Ok(url)
}

pub struct ModelClient {
    http: Client,
    models_url: Url,
    api_key: String,
}

impl ModelClient {
    pub fn new(endpoint: &str, api_key: &str) -> Result<Self, DiscoveryError> {
        let models_url = models_url(endpoint)?;
        let http = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .redirect(Policy::none())
            .build()
            .map_err(DiscoveryError::from_request)?;
        Ok(Self { http, models_url, api_key: api_key.trim().to_owned() })
    }

    pub async fn models(&self) -> Result<Vec<Model>, DiscoveryError> {
        let mut response = self
            .http
            .get(self.models_url.clone())
            .bearer_auth(&self.api_key)
            .send()
            .await
            .map_err(DiscoveryError::from_request)?;
        let status = response.status();
        if !status.is_success() {
            return Err(DiscoveryError::from_status(status));
        }

        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(DiscoveryError::from_request)? {
            if chunk.len() > MAX_RESPONSE_BYTES - body.len() {
                return Err(DiscoveryError::invalid_response());
            }
            body.extend_from_slice(&chunk);
        }
        let mut models: ModelList =
            serde_json::from_slice(&body).map_err(|_| DiscoveryError::invalid_response())?;
        let mut seen = HashSet::new();
        models.data.retain_mut(|model| {
            let id = model.id.trim();
            if id.len() != model.id.len() {
                model.id = id.to_owned();
            }
            !model.id.is_empty() && seen.insert(model.id.clone())
        });
        Ok(models.data)
    }
}
