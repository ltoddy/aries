mod builder;
mod error;

use aries_communicate::Notifier;
use futures::StreamExt;
use rig::agent::{MultiTurnStreamItem, PromptResponse};
use rig::completion::{Message, PromptError};
use rig::providers::openai::wire::OpenAiWire;
use rig::{Agent, Model};

pub use self::builder::Builder;
pub use self::error::AriesError;

pub type AriesResult<T, E = AriesError> = Result<T, E>;

#[derive(Clone)]
pub struct AriesAgent {
    inner: Agent,
    notifier: Notifier,
}

impl AriesAgent {
    pub fn new(inner: Agent, notifier: Notifier) -> Self {
        Self { inner, notifier }
    }

    #[allow(clippy::result_large_err)]
    pub async fn prompt<I, T>(
        &self,
        prompt: impl Into<Message>,
        history: I,
    ) -> Result<PromptResponse, PromptError>
    where
        I: IntoIterator<Item = T>,
        T: Into<Message>,
    {
        let stream = self.inner.prompt(prompt).history(history).stream();
        tokio::pin!(stream);

        let mut prompt_res = PromptResponse::new("", Default::default());
        while let Some(chunk) = stream.next().await {
            match chunk {
                Ok(item) => {
                    if let MultiTurnStreamItem::FinalResponse(ref res) = item {
                        prompt_res = res.clone();
                    }

                    self.notifier.send_stream_item(item);
                },
                Err(err) => return Err(err),
            }
        }

        Ok(prompt_res)
    }

    pub fn set_model(&mut self, model: Model<OpenAiWire>) {
        self.inner.set_model(model);
    }

    pub fn preamble(&self) -> String {
        let spec = self.inner.run_spec();
        spec.preamble.unwrap_or_default()
    }
}
