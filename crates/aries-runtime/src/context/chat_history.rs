use std::io;
use std::path::{Path, PathBuf};

use rig::completion::Message;
use tracing::error;

#[derive(Clone, Debug)]
pub struct ChatHistory {
    file_path: PathBuf,
}

impl ChatHistory {
    const FILENAME: &str = "chat-history.jsonl";

    pub fn new(root_dir: impl AsRef<Path>) -> Self {
        let root_dir = root_dir.as_ref();
        let file_path = root_dir.join(ChatHistory::FILENAME);

        Self { file_path }
    }

    pub async fn append<'a>(&self, messages: impl IntoIterator<Item = &'a Message>) {
        let mut messages = messages.into_iter().peekable();
        if messages.peek().is_none() {
            return;
        }

        if let Err(err) = tokio_jsonl::append_all(&self.file_path, messages).await {
            error!(path = %self.file_path.display(), err = %err, "failed to append chat history");
        }
    }

    pub async fn overwrite(&self, messages: &[Message]) -> io::Result<()> {
        tokio_jsonl::write_all(&self.file_path, messages).await.map_err(|err| match err {
            tokio_jsonl::Error::Io(err) => err,
            err => io::Error::other(err),
        })
    }

    pub async fn messages(&self) -> io::Result<Vec<Message>> {
        match tokio_jsonl::read_all(&self.file_path).await {
            Ok(messages) => Ok(messages),
            Err(tokio_jsonl::Error::Io(err)) if err.kind() == io::ErrorKind::NotFound => {
                Ok(Vec::new())
            },
            Err(err) => Err(io::Error::other(err)),
        }
    }
}
