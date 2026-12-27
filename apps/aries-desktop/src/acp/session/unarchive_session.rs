use std::time::Duration;

use agent_client_protocol::Agent;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{SessionId, UnarchiveSessionRequest};

use crate::acp::error::RequestError;
use crate::i18n::session as text;

pub async fn unarchive_session(
    connection: &ConnectionTo<Agent>,
    session_id: SessionId,
) -> Result<(), RequestError> {
    tokio::time::timeout(
        Duration::from_secs(30),
        connection.send_request(UnarchiveSessionRequest::new(session_id)).block_task(),
    )
    .await
    .map_err(|source| RequestError::timeout(text::restore_timeout(), source))?
    .map(|_| ())
    .map_err(RequestError::from)
}
