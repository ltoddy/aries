use std::collections::HashSet;
use std::time::Duration;

use aries_apis::{Error, Model, OpenAICompatibleClient};

use crate::i18n::settings as text;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);

pub async fn fetch_models(
    endpoint: String,
    api_key: impl AsRef<str>,
) -> Result<Vec<Model>, text::Message> {
    let api_key = api_key.as_ref();
    let client = OpenAICompatibleClient::new(endpoint, api_key.trim()).map_err(error_message)?;
    let mut models = tokio::time::timeout(REQUEST_TIMEOUT, client.models())
        .await
        .map_err(|_| text::model_list_unavailable as text::Message)?
        .map_err(error_message)?;

    let mut seen = HashSet::new();
    models.retain_mut(|model| {
        let id = model.id.trim();
        if id.len() != model.id.len() {
            model.id = id.to_owned();
        }
        !model.id.is_empty() && seen.insert(model.id.clone())
    });
    Ok(models)
}

fn error_message(error: Error) -> text::Message {
    match error {
        Error::HttpStatus(status) if matches!(status.as_u16(), 401 | 403) => {
            text::model_list_unauthorized
        },
        _ => text::model_list_unavailable,
    }
}
