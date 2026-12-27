use std::time::Duration;

use agent_client_protocol::Agent;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::SetSessionTitleRequest;

use crate::acp::error::RequestError;
use crate::i18n::session as text;

pub async fn set_session_title(
    connection: &ConnectionTo<Agent>,
    request: SetSessionTitleRequest,
) -> Result<String, RequestError> {
    tokio::time::timeout(Duration::from_secs(30), connection.send_request(request).block_task())
        .await
        .map_err(|source| RequestError::timeout(text::rename_timeout(), source))?
        .map(|response| response.title)
        .map_err(RequestError::from)
}
