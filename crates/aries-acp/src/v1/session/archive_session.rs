use agent_client_protocol::v1::schema::{
    self, ArchiveSessionRequest, ArchiveSessionResponse, Notice, NoticeSeverity,
    SessionNotification, SessionUpdate,
};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{Client, Error};
use aries_runtime::registry::SharedRegistry;
use tracing::{info, instrument};

#[instrument(name = "acp.archive_session", skip_all, fields(session_id = %req.session_id))]
pub async fn archive_session(
    req: ArchiveSessionRequest,
    responder: Responder<ArchiveSessionResponse>,
    cx: ConnectionTo<Client>,
    registry: &SharedRegistry,
) -> Result<(), Error> {
    info!("Received archive session request {req:?}");

    let session_id = req.session_id.to_string();
    let session = {
        let registry = registry.lock().await;
        let Some(session) = registry.session(&session_id) else {
            return responder
                .respond_with_error(schema::Error::resource_not_found(Some(session_id)).into());
        };
        session
    };

    let _ = match session.archive_session().await {
        Ok(_) => cx.send_notification(SessionNotification::new(
            session.id(),
            SessionUpdate::Notice(
                Notice::new(NoticeSeverity::Info, "Session archived")
                    .description("You can unarchive this session later."),
            ),
        )),
        Err(err) => return responder.respond_with_internal_error(err.to_string()),
    };

    let resp = ArchiveSessionResponse::new();
    responder.respond(resp)
}
