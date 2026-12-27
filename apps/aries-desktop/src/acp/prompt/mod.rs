mod session_update;

use std::ops::ControlFlow;
use std::time::Duration;

use agent_client_protocol::v1::schema::{
    CancelNotification, ContentBlock, PromptRequest, SessionId,
};

pub use self::session_update::forward_session_update;
use crate::acp::cancel::cancel_prompt;
use crate::acp::connection::{self, AgentConnection};
use crate::acp::error::RequestError;
use crate::acp::{Command, Event};

pub async fn prompt(
    connection: &AgentConnection,
    session_id: SessionId,
    content: Vec<ContentBlock>,
    stop_timeout: Duration,
) -> Result<ControlFlow<()>, RequestError> {
    if content.is_empty() {
        return Ok(ControlFlow::Continue(()));
    }
    connection.set_cancelled(false);
    let response = connection
        .client()
        .send_request(PromptRequest::new(session_id.clone(), content))
        .block_task();
    tokio::pin!(response);
    let deadline = tokio::time::sleep(stop_timeout);
    tokio::pin!(deadline);
    let mut cancel = Some(CancelNotification::new(session_id));
    let result = loop {
        tokio::select! {
            biased;
            result = &mut response => break result,
            _ = &mut deadline, if cancel.is_none() => return Err(RequestError::CancellationTimeout),
            _ = connection.client().incoming_closed() => return Err(connection::closed().into()),
            command = connection.commands().recv() => match command {
                Ok(Command::Cancel) => {
                    if let Some(notification) = cancel.take() {
                        cancel_prompt(connection, notification)?;
                        deadline.as_mut().reset(tokio::time::Instant::now() + stop_timeout);
                    }
                }
                Ok(command) => connection.dispatch_while_busy(command).await,
                Err(_) => return Ok(ControlFlow::Break(())),
            },
        }
    };
    connection.emit(Event::Finished(result)).await;
    Ok(ControlFlow::Continue(()))
}
