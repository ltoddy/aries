use reqwest::StatusCode;
use thiserror::Error;
use url::ParseError;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    #[error("failed to build HTTP client: {0}")]
    BuildClient(#[source] reqwest::Error),
    #[error("invalid base URL: {0}")]
    ParseBaseUrl(#[source] ParseError),
    #[error("failed to resolve /models against the base URL: {0}")]
    JoinModelsUrl(#[source] ParseError),
    #[error("failed to send models request: {0}")]
    RequestModels(#[source] reqwest::Error),
    #[error("models endpoint returned HTTP {0}")]
    HttpStatus(StatusCode),
    #[error("failed to decode models response: {0}")]
    DecodeModels(#[source] reqwest::Error),
}

impl Error {
    pub fn build_client(source: reqwest::Error) -> Self {
        Self::BuildClient(source)
    }

    pub fn parse_base_url(source: ParseError) -> Self {
        Self::ParseBaseUrl(source)
    }

    pub fn join_models_url(source: ParseError) -> Self {
        Self::JoinModelsUrl(source)
    }

    pub fn request_models(source: reqwest::Error) -> Self {
        Self::RequestModels(source)
    }

    pub fn http_status(status: StatusCode) -> Self {
        Self::HttpStatus(status)
    }

    pub fn decode_models(source: reqwest::Error) -> Self {
        Self::DecodeModels(source)
    }
}
