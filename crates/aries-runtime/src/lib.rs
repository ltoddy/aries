pub mod agent;
pub mod context;
pub mod hooks;
mod mcp;
pub mod memory;
pub mod middleware;
pub mod preamble;
pub mod registry;
pub mod sandbox;
pub mod session;
pub mod settings;
pub mod state;
pub mod tools;

use std::time::Duration;

use aries_settings::{ModelConfig, Provider};
use http::HeaderMap;
use reqwest_retry::RetryTransientMiddleware;
use reqwest_retry::policies::ExponentialBackoff;
use rig::Model;
use rig::providers::openai;
use rig::providers::openai::wire::OpenAiWire;
use rig::rig_reqwest::ReqwestMiddlewareClient;

pub fn create_model(config: &ModelConfig) -> Result<Model<OpenAiWire>, session::SessionError> {
    let default_headers = HeaderMap::new();
    let http_client = reqwest::Client::builder()
        .default_headers(default_headers)
        .connect_timeout(Duration::from_mins(1))
        .build()
        .map_err(session::SessionError::build_client)?;

    let retry = RetryTransientMiddleware::new_with_policy_and_strategy(
        ExponentialBackoff::builder().base(1).build_with_max_retries(5),
        middleware::RetryStrategy,
    );
    let http_client = reqwest_middleware::ClientBuilder::new(http_client)
        .with(retry)
        .with(middleware::LogRequestMiddleware)
        .build();

    let client_config = match config.provider {
        Provider::DeepSeek => {
            openai::OpenAIConfig::with_key(&openai::wire::DEEPSEEK, &config.api_key)
        },
        Provider::OpenRouter => {
            openai::OpenAIConfig::with_key(&openai::wire::OPENROUTER, &config.api_key)
        },
        Provider::OpenAI | Provider::OpenAICompatible(_) => {
            openai::OpenAIConfig::new(&config.api_key)
        },
    };
    let client = client_config
        .with_base_url(&config.base_url)
        .connect(ReqwestMiddlewareClient::from(http_client));

    Ok(client.completion(&config.model))
}
