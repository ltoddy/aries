use std::time::Duration;

use agent_client_protocol::Agent;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{ForkSessionRequest, ForkSessionResponse};

use crate::acp::error::RequestError;
use crate::i18n::session as text;

pub async fn fork_session(
    connection: &ConnectionTo<Agent>,
    request: ForkSessionRequest,
) -> Result<ForkSessionResponse, RequestError> {
    tokio::time::timeout(Duration::from_secs(30), connection.send_request(request).block_task())
        .await
        .map_err(|source| RequestError::timeout(text::fork_timeout(), source))?
        .map_err(RequestError::from)
}
