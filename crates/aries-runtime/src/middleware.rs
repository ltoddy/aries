use http::{Extensions, StatusCode};
use reqwest_middleware::{Middleware, Next};
use reqwest_retry::{Retryable, RetryableStrategy};
use tracing::info;

#[derive(Debug)]
pub struct LogRequestMiddleware;

#[async_trait::async_trait]
impl Middleware for LogRequestMiddleware {
    async fn handle(
        &self,
        req: reqwest::Request,
        extensions: &mut Extensions,
        next: Next<'_>,
    ) -> reqwest_middleware::Result<reqwest::Response> {
        let body = req
            .body()
            .and_then(reqwest::Body::as_bytes)
            .map(String::from_utf8_lossy)
            .unwrap_or_default();
        info!(method = %req.method(), url = %req.url(), body = %body, "http request");
        next.run(req, extensions).await
    }
}

#[derive(Debug)]
pub struct RetryStrategy;

impl RetryableStrategy for RetryStrategy {
    fn handle(
        &self,
        resp: &Result<reqwest::Response, reqwest_middleware::Error>,
    ) -> Option<reqwest_retry::Retryable> {
        let Ok(res) = resp else { return None };

        let status = res.status();
        if status == StatusCode::TOO_MANY_REQUESTS {
            return Some(Retryable::Transient);
        }
        if status.is_server_error() {
            return Some(Retryable::Transient);
        }
        None
    }
}
