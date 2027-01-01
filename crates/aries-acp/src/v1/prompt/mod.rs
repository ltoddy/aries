pub mod message;
pub mod plan;
pub mod session_update;
pub mod usage;

use agent_client_protocol::schema::MaybeUndefined;
use agent_client_protocol::v1::schema::{
    self, PromptRequest, PromptResponse, SessionInfoUpdate, SessionNotification, SessionUpdate,
};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{Client, Error};
use aries_communicate::AgentEvent;
use aries_runtime::registry::SharedRegistry;
use aries_runtime::session::StopReason;
use jiff::Timestamp;
use tracing::info;

use self::message::into_user_contents;
use self::session_update::{SessionUpdateState, SessionUpdates};

pub async fn prompt(
    req: PromptRequest,
    responder: Responder<PromptResponse>,
    cx: ConnectionTo<Client>,
    registry: &SharedRegistry,
) -> Result<(), Error> {
    info!(content_blocks = req.prompt.len(), "Received prompt request");

    let session_id = req.session_id.to_string();
    let session = {
        let registry = registry.lock().await;
        let Some(session) = registry.session(&session_id) else {
            return responder
                .respond_with_error(schema::Error::resource_not_found(Some(session_id)).into());
        };
        session
    };

    let context_window = session.context_window();
    let mut update_state = SessionUpdateState::default();
    let callback = |event: AgentEvent| {
        for update in SessionUpdates::from_event(event, context_window, &mut update_state) {
            let _ = cx.send_notification(SessionNotification::new(session_id.clone(), update));
        }
        std::future::ready(())
    };

    let result = session.prompt(into_user_contents(req.prompt), callback).await;
    let stop_reason = match result {
        Ok(StopReason::EndTurn(_)) => schema::StopReason::EndTurn,
        Ok(StopReason::MaxTokens) => schema::StopReason::MaxTokens,
        Ok(StopReason::MaxTurnRequests { .. }) => schema::StopReason::MaxTurnRequests,
        Ok(StopReason::Refusal) => schema::StopReason::Refusal,
        Ok(StopReason::Cancelled) => schema::StopReason::Cancelled,
        Err(err) => return responder.respond_with_internal_error(err.to_string()),
    };

    let now = Timestamp::now();
    let update =
        SessionInfoUpdate::new().title(MaybeUndefined::default()).updated_at(now.to_string());
    let _ = cx.send_notification(SessionNotification::new(
        session_id,
        SessionUpdate::SessionInfoUpdate(update),
    ));

    responder.respond(PromptResponse::new(stop_reason))
}
