use crate::session::{Session, SessionError};

impl Session {
    pub async fn rewind_session(&self, cursor_id: impl AsRef<str>) -> Result<(), SessionError> {
        let cursor_id = cursor_id.as_ref();
        let keep_lines = cursor_id.parse::<usize>().unwrap_or(usize::MAX);

        let messages = self.chat_history.messages().await.map_err(SessionError::io)?;
        let history = self.chat_context.history().await;

        let history = history.into_iter().take(keep_lines).collect::<Vec<_>>();
        self.chat_context.overwrite(history).await;

        let messages = messages.into_iter().take(keep_lines).collect::<Vec<_>>();
        self.chat_history.overwrite(&messages).await.map_err(SessionError::io)?;

        Ok(())
    }
}
