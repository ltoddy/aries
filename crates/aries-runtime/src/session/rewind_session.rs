use std::io;

use crate::session::{Session, SessionError};

impl Session {
    pub async fn rewind_session(
        &self,
        history_keep: usize,
        context_keep: usize,
    ) -> Result<(), SessionError> {
        let messages = self.chat_history.messages().await.map_err(SessionError::io)?;
        let history = self.chat_context.history().await;
        if history_keep > messages.len() || context_keep > history.len() {
            return Err(SessionError::io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "rewind position exceeds saved history",
            )));
        }

        let messages = messages.into_iter().take(history_keep).collect::<Vec<_>>();
        self.chat_history.overwrite(&messages).await.map_err(SessionError::io)?;

        let history = history.into_iter().take(context_keep).collect::<Vec<_>>();
        self.chat_context.overwrite(history).await;

        Ok(())
    }
}
