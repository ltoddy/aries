use std::time::Duration;

use agent_client_protocol::Agent;
use agent_client_protocol::v1::ConnectionTo;
use agent_client_protocol::v1::schema::{
    ArchiveSessionRequest, ForkSessionRequest, ForkSessionResponse, RewindSessionRequest,
    SessionId, SetSessionTitleRequest, UnarchiveSessionRequest,
};

use crate::acp::requests::RequestError;
use crate::i18n::session as text;

pub async fn set_title(
    connection: &ConnectionTo<Agent>,
    request: SetSessionTitleRequest,
) -> Result<String, RequestError> {
    tokio::time::timeout(Duration::from_secs(30), connection.send_request(request).block_task())
        .await
        .map_err(|source| RequestError::timeout(text::rename_timeout(), source))?
        .map(|response| response.title)
        .map_err(RequestError::from)
}

pub async fn archive(
    connection: &ConnectionTo<Agent>,
    session_id: SessionId,
) -> Result<(), RequestError> {
    tokio::time::timeout(
        Duration::from_secs(30),
        connection.send_request(ArchiveSessionRequest::new(session_id)).block_task(),
    )
    .await
    .map_err(|source| RequestError::timeout(text::archive_timeout(), source))?
    .map(|_| ())
    .map_err(RequestError::from)
}

pub async fn unarchive(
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

pub async fn rewind(
    connection: &ConnectionTo<Agent>,
    request: RewindSessionRequest,
) -> Result<(), RequestError> {
    tokio::time::timeout(Duration::from_secs(30), connection.send_request(request).block_task())
        .await
        .map_err(|source| RequestError::timeout(text::rewind_timeout(), source))?
        .map(|_| ())
        .map_err(RequestError::from)
}

pub async fn fork(
    connection: &ConnectionTo<Agent>,
    request: ForkSessionRequest,
) -> Result<ForkSessionResponse, RequestError> {
    tokio::time::timeout(Duration::from_secs(30), connection.send_request(request).block_task())
        .await
        .map_err(|source| RequestError::timeout(text::fork_timeout(), source))?
        .map_err(RequestError::from)
}
