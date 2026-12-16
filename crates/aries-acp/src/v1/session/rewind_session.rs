use agent_client_protocol::v1::schema::{
    RewindSessionRequest, RewindSessionResponse, SessionNotification, SessionRewound, SessionUpdate,
};
use agent_client_protocol::v1::{ConnectionTo, Responder, schema};
use agent_client_protocol::{Client, Error};
use aries_runtime::registry::SharedRegistry;

use crate::v1::cursors::Cursors;

pub async fn rewind_session(
    req: RewindSessionRequest,
    responder: Responder<RewindSessionResponse>,
    cx: ConnectionTo<Client>,
    registry: &SharedRegistry,
    cursors: &Cursors,
) -> Result<(), Error> {
    let session_id = req.session_id.to_string();
    let Some(cursor) = cursors.find(&session_id, &req.cursor_id) else {
        return responder
            .respond_with_error(Error::invalid_params().data("unknown rewind cursor for session"));
    };
    let session = {
        let registry = registry.lock().await;
        let Some(session) = registry.session(&session_id) else {
            return responder
                .respond_with_error(schema::Error::resource_not_found(Some(session_id)).into());
        };
        session
    };

    let Ok(context) = session.context().await else {
        return responder.respond_with_error(Error::invalid_params().data("session is busy"));
    };
    if !cursor.matches(&context) {
        cursors.remove(&session_id, &req.cursor_id);
        return responder
            .respond_with_error(Error::invalid_params().data("rewind cursor is no longer valid"));
    }

    if let Err(err) = session.rewind_session(cursor.history_keep(), cursor.context_keep()).await {
        return responder.respond_with_internal_error(err.to_string());
    }
    cursors.retain_before(&session_id, cursor.history_keep());

    cx.send_notification(SessionNotification::new(
        req.session_id,
        SessionUpdate::SessionRewound(SessionRewound::new(req.cursor_id)),
    ))?;
    let resp = RewindSessionResponse::new();
    responder.respond(resp)
}
