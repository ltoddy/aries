use agent_client_protocol::v1::schema::{
    Notice, NoticeSeverity, SessionNotification, SessionUpdate, UnarchiveSessionRequest,
    UnarchiveSessionResponse,
};
use agent_client_protocol::v1::{ConnectionTo, Responder, schema};
use agent_client_protocol::{Client, Error};
use aries_runtime::registry::SharedRegistry;
use tracing::info;

pub async fn unarchive_session(
    req: UnarchiveSessionRequest,
    responder: Responder<UnarchiveSessionResponse>,
    cx: ConnectionTo<Client>,
    registry: &SharedRegistry,
) -> Result<(), Error> {
    info!("Received unarchive session request {req:?}");

    let session_id = req.session_id.to_string();
    let session = {
        let registry = registry.lock().await;
        let Some(session) = registry.session(&session_id) else {
            return responder
                .respond_with_error(schema::Error::resource_not_found(Some(session_id)).into());
        };
        session
    };

    let _ = match session.unarchive_session().await {
        Ok(_) => cx.send_notification(SessionNotification::new(
            session.id(),
            SessionUpdate::Notice(
                Notice::new(NoticeSeverity::Info, "Session unarchived")
                    .description("You can continue this session or archive it again later."),
            ),
        )),
        Err(err) => return responder.respond_with_internal_error(err.to_string()),
    };

    let resp = UnarchiveSessionResponse::new();
    responder.respond(resp)
}
