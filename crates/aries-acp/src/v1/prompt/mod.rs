pub mod message;
pub mod plan;
pub mod session_update;

use agent_client_protocol::schema::MaybeUndefined;
use agent_client_protocol::v1::schema::{
    self, PromptRequest, PromptResponse, SessionInfoUpdate, SessionNotification, SessionUpdate,
    StopReason, Usage,
};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{Client, Error};
use aries_communicate::AgentEvent;
use aries_runtime::registry::SharedRegistry;
use aries_runtime::session::PromptOutcome;
use jiff::Timestamp;
use tracing::{info, instrument};

use self::message::UserMessage;
use self::session_update::SessionUpdates;

#[instrument(name = "acp.prompt", skip_all, fields(session_id = %req.session_id))]
pub async fn prompt(
    req: PromptRequest,
    responder: Responder<PromptResponse>,
    cx: ConnectionTo<Client>,
    registry: &SharedRegistry,
) -> Result<(), Error> {
    info!(content_blocks = req.prompt.len(), "Received prompt request");

    let session_id = req.session_id.to_string();
    let prompt = UserMessage::new(req.prompt);
    let session = {
        let registry = registry.lock().await;
        let Some(session) = registry.session(&session_id) else {
            return responder
                .respond_with_error(schema::Error::resource_not_found(Some(session_id)).into());
        };
        session
    };

    let context_window = session.context_window();
    let callback = |event: AgentEvent| {
        for update in SessionUpdates::from_event(event, context_window) {
            let _ = cx.send_notification(SessionNotification::new(session_id.clone(), update));
        }
        std::future::ready(())
    };

    // TODO: 这里使用了 prompt.0 这个设计比较丑陋, 下个 commit 重新设计一下类型之间的转换.
    let result = session.prompt(prompt.0, callback).await;
    let (stop_reason, usage) = match result {
        Ok(PromptOutcome::Completed(final_res)) => {
            let usage = final_res.usage();
            let total_tokens = usage.total_tokens.unwrap_or(0);
            let input_tokens = usage.input_tokens.unwrap_or(0);
            let output_tokens = usage.output_tokens.unwrap_or(0);
            let thought_tokens = usage.reasoning_tokens.unwrap_or(0);
            let cached_read_tokens = usage.cached_input_tokens.unwrap_or(0);
            let cached_write_tokens = usage.cache_creation_input_tokens.unwrap_or(0);

            let usage = Usage::new(total_tokens, input_tokens, output_tokens)
                .thought_tokens(thought_tokens)
                .cached_read_tokens(cached_read_tokens)
                .cached_write_tokens(cached_write_tokens);

            (StopReason::EndTurn, Some(usage))
        },
        Ok(PromptOutcome::Cancelled(_)) => (StopReason::Cancelled, None),
        Err(err) => return responder.respond_with_internal_error(err.to_string()),
    };

    let now = Timestamp::now();
    let update =
        SessionInfoUpdate::new().title(MaybeUndefined::default()).updated_at(now.to_string());
    let _ = cx.send_notification(SessionNotification::new(
        session_id,
        SessionUpdate::SessionInfoUpdate(update),
    ));

    responder.respond(PromptResponse::new(stop_reason).usage(usage))
}
