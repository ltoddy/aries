use agent_client_protocol::v1::schema::{
    AvailableCommand, AvailableCommandInput, AvailableCommandsUpdate, LoadSessionRequest,
    LoadSessionResponse, SessionNotification, SessionUpdate, UnstructuredCommandInput,
};
use agent_client_protocol::v1::{ConnectionTo, Responder};
use agent_client_protocol::{Client, Error};
use aries_runtime::registry::SharedRegistry;
use aries_runtime::session::DEFAULT_AGENT_NAME;
use itertools::Itertools;
use rig::completion::Message;
use rig::message::UserContent;
use tracing::{info, instrument};

use crate::v1::cursors::{Cursors, RewindCursor};
use crate::v1::mcp::McpServers;
use crate::v1::prompt::session_update::SessionUpdates;
use crate::v1::session::config::{config_options, modes};

fn is_user_prompt(message: &Message) -> bool {
    let Message::User { content } = message else {
        return false;
    };
    content.iter().any(|content| !matches!(content, UserContent::ToolResult(_)))
}

fn align_history(messages: &[Message], context: &[Message]) -> Vec<Option<usize>> {
    let mut positions = vec![None; messages.len()];
    let mut context_index = context.len();
    for index in (0..messages.len()).rev() {
        if !is_user_prompt(&messages[index]) {
            continue;
        }
        while context_index > 0 && context[context_index - 1] != messages[index] {
            context_index -= 1;
        }
        if context_index == 0 {
            break;
        }
        context_index -= 1;
        positions[index] = Some(context_index);
    }
    positions
}

#[instrument(name = "acp.load_session", skip_all, fields(session_id = %req.session_id))]
pub async fn load_session(
    req: LoadSessionRequest,
    responder: Responder<LoadSessionResponse>,
    cx: ConnectionTo<Client>,
    registry: &SharedRegistry,
    cursors: &Cursors,
) -> Result<(), Error> {
    info!("Received list sessions request {req:?}");

    let session_id = req.session_id.to_string();
    let mut registry = registry.lock().await;

    let mcp_servers = McpServers::new(req.mcp_servers);
    let mcp_config = mcp_servers.into();
    let session = match registry.load_session(session_id, mcp_config).await {
        Ok(session) => session,
        Err(err) => return responder.respond_with_internal_error(err.to_string()),
    };
    drop(registry);

    let session_id = session.id();
    let messages = match session.history().await {
        Ok(messages) => messages,
        Err(err) => {
            return responder.respond_with_internal_error(format!(
                "failed to load history for session `{session_id}`: {err}"
            ));
        },
    };
    let context = session.context().await.unwrap_or_default();
    let mut previous = cursors.take_for_replay(&session_id);
    let positions = align_history(&messages, &context);
    for (index, (message, context_keep)) in messages.into_iter().zip(positions).enumerate() {
        let cursor = context_keep
            .filter(|_| cursors.enabled())
            .map(|keep| cursors.add(&session_id, index, &context[..keep], previous.remove(&index)));
        let message_id = cursor.as_ref().map(RewindCursor::message_id).cloned();
        for update in SessionUpdates::from_history(vec![(message, message_id)]) {
            let _ = cx.send_notification(SessionNotification::new(session_id.clone(), update));
        }
        if let Some(cursor) = cursor {
            let _ = cx.send_notification(SessionNotification::new(
                session_id.clone(),
                SessionUpdate::CursorUpdate(cursor.update()),
            ));
        }
    }

    let available_commands = session
        .list_available_commands()
        .await
        .into_iter()
        .map(|c| {
            AvailableCommand::new(c.name, c.description).input(c.argument_hint.map(|hint| {
                AvailableCommandInput::Unstructured(UnstructuredCommandInput::new(hint))
            }))
        })
        .collect_vec();
    let _ = cx.send_notification(SessionNotification::new(
        session_id,
        SessionUpdate::AvailableCommandsUpdate(AvailableCommandsUpdate::new(available_commands)),
    ));

    let snapshot = session.snapshot().await;
    let modes = match modes(DEFAULT_AGENT_NAME, snapshot.agents()) {
        Ok(modes) => modes,
        Err(err) => return responder.respond_with_internal_error(err.to_string()),
    };
    let config_options = config_options(
        snapshot.setting(),
        snapshot.sandbox_mode(),
        snapshot.mode(),
        snapshot.agents(),
        snapshot.thought_level(),
    );
    let resp = LoadSessionResponse::new().modes(modes).config_options(config_options);
    responder.respond(resp)
}
