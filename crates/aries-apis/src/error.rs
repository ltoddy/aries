use std::{error, fmt};

use reqwest::StatusCode;
use url::ParseError;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug)]
pub enum Error {
    BuildClient(reqwest::Error),
    ParseBaseUrl(ParseError),
    JoinModelsUrl(ParseError),
    RequestModels(reqwest::Error),
    HttpStatus(StatusCode),
    DecodeModels(reqwest::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BuildClient(source) => write!(f, "failed to build HTTP client: {source}"),
            Self::ParseBaseUrl(source) => write!(f, "invalid base URL: {source}"),
            Self::JoinModelsUrl(source) => {
                write!(f, "failed to resolve /models against the base URL: {source}")
            },
            Self::RequestModels(source) => write!(f, "failed to send models request: {source}"),
            Self::HttpStatus(status) => write!(f, "models endpoint returned HTTP {status}"),
            Self::DecodeModels(source) => write!(f, "failed to decode models response: {source}"),
        }
    }
}

impl error::Error for Error {
    fn source(&self) -> Option<&(dyn error::Error + 'static)> {
        match self {
            Self::BuildClient(source)
            | Self::RequestModels(source)
            | Self::DecodeModels(source) => Some(source),
            Self::ParseBaseUrl(source) | Self::JoinModelsUrl(source) => Some(source),
            Self::HttpStatus(_) => None,
        }
    }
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
