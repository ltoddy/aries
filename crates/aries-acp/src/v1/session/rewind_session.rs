use agent_client_protocol::v1::schema::{RewindSessionRequest, RewindSessionResponse};
use agent_client_protocol::v1::{ConnectionTo, Responder, schema};
use agent_client_protocol::{Client, Error};
use aries_runtime::registry::SharedRegistry;

pub async fn rewind_session(
    req: RewindSessionRequest,
    responder: Responder<RewindSessionResponse>,
    _: ConnectionTo<Client>,
    registry: &SharedRegistry,
) -> Result<(), Error> {
    let session_id = req.session_id.to_string();
    let cursor_id = req.cursor_id.to_string();
    let session = {
        let registry = registry.lock().await;
        let Some(session) = registry.session(&session_id) else {
            return responder
                .respond_with_error(schema::Error::resource_not_found(Some(session_id)).into());
        };
        session
    };

    if let Err(err) = session.rewind_session(cursor_id).await {
        return responder.respond_with_internal_error(err.to_string());
    };

    let resp = RewindSessionResponse::new();
    responder.respond(resp)
}
