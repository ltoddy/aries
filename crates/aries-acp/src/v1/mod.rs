pub mod auth;
pub mod cancel;
mod cursors;
pub mod ext;
pub mod initialize;
pub mod logout;
pub mod mcp;
pub mod prompt;
pub mod provider;
pub mod quota;
pub mod session;

use std::sync::Arc;

use agent_client_protocol::v1::schema::PromptRequest;
use agent_client_protocol::{Agent, ConnectTo, on_receive_notification, on_receive_request};
use aries_init::GlobalContext;
use aries_settings::Setting;
use tokio::sync::Mutex;
use tracing::error;

use self::auth::{auth_status, authenticate};
use self::cancel::{cancel, cancel_request};
use self::cursors::Cursors;
use self::initialize::initialize;
use self::logout::logout;
use self::prompt::prompt;
use self::provider::{disable_provider, list_providers, set_provider};
use self::quota::quota_status;
use self::session::{
    archive_session, close_session, delete_session, fork_session, list_session, load_session,
    new_session, resume_session, rewind_session, session_options, session_status,
    set_session_config_option, set_session_mode, set_session_title, unarchive_session,
};

pub async fn run(
    gctx: GlobalContext,
    setting: Setting,
    transport: impl ConnectTo<Agent> + 'static,
) -> Result<(), agent_client_protocol::Error> {
    let registry: aries_runtime::registry::SharedRegistry = Arc::new(Mutex::new(
        aries_runtime::registry::SessionRegistry::new(gctx, setting)
            .await
            .map_err(|e| agent_client_protocol::Error::internal_error().data(e.to_string()))?,
    ));

    let cursors = Arc::new(Cursors::new());

    Agent
        .v1()
        .name("aries")
        .on_receive_request(
            {
                let cursors = cursors.clone();
                async move |req, responder, cx| initialize(req, responder, cx, &cursors).await
            },
            on_receive_request!(),
        )
        .on_receive_request(authenticate, on_receive_request!())
        .on_receive_request(auth_status, on_receive_request!())
        .on_receive_request(logout, on_receive_request!())
        .on_receive_request(quota_status, on_receive_request!())
        .on_receive_request(list_providers, on_receive_request!())
        .on_receive_request(set_provider, on_receive_request!())
        .on_receive_request(disable_provider, on_receive_request!())
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| new_session(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                let cursors = cursors.clone();
                async move |req, responder, cx| {
                    load_session(req, responder, cx, &registry, &cursors).await
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| resume_session(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| fork_session(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                let cursors = cursors.clone();
                async move |req, responder, cx| {
                    rewind_session(req, responder, cx, &registry, &cursors).await
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| list_session(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| close_session(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| delete_session(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| archive_session(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| {
                    unarchive_session(req, responder, cx, &registry).await
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| session_status(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| session_options(req, responder, cx, &registry).await
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| {
                    set_session_title(req, responder, cx, &registry).await
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| {
                    set_session_mode(req, responder, cx, &registry).await
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req, responder, cx| {
                    set_session_config_option(req, responder, cx, &registry).await
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(
            {
                let registry = registry.clone();
                async move |req: PromptRequest, responder, cx| {
                    let session_id = req.session_id.to_string();
                    let connection = cx.clone();
                    let registry = registry.clone();
                    let cursors = cursors.clone();
                    cx.spawn(async move {
                        if let Err(error) =
                            prompt(req, responder, connection, &registry, &cursors).await
                        {
                            error!(%session_id, error = ?error, "Failed to handle prompt request");
                        }
                        Ok(())
                    })
                }
            },
            on_receive_request!(),
        )
        .on_receive_request(mcp::message, on_receive_request!())
        .on_receive_request(ext::message, on_receive_request!())
        .on_receive_notification(cancel_request, on_receive_notification!())
        .on_receive_notification(
            async move |args, cx| cancel(args, cx, &registry).await,
            on_receive_notification!(),
        )
        .on_receive_notification(mcp::message_notification, on_receive_notification!())
        .on_receive_notification(ext::message_notification, on_receive_notification!())
        .connect_to(transport)
        .await?;

    Ok(())
}
