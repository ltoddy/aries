mod tool;

use std::collections::HashMap;

use aries_extension::mcp::{Http, McpDefinition, McpServerConfig, Sse, Stdio};
use futures::future;
use http::{HeaderName, HeaderValue};
use rig::tool::rmcp::{McpClientError, McpClientHandler, McpConnection};
use rig::tool::server::ToolServerHandle;
use rmcp::model::{ClientCapabilities, ClientConfig, Implementation};
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
use rmcp::transport::{ConfigureCommandExt, StreamableHttpClientTransport, TokioChildProcess};
use thiserror::Error;
use tracing::{info, warn};

use self::tool::NamespacedToolSink;

const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(30);

pub async fn connect(
    mcps: &[McpDefinition],
    tool_server_handle: ToolServerHandle,
) -> Vec<McpConnection> {
    let mcp_servers = mcps.iter().flat_map(|c| &c.mcp_servers);

    future::join_all(mcp_servers.map(|(server_name, server_config)| {
        connect_one(server_name, server_config, tool_server_handle.clone())
    }))
    .await
    .into_iter()
    .flatten()
    .collect()
}

async fn connect_one(
    server_name: &str,
    config: &McpServerConfig,
    tool_server_handle: ToolServerHandle,
) -> Result<McpConnection, McpConnectError> {
    info!(server = %server_name, "Connecting to mcp server");

    let client_config = ClientConfig::new(ClientCapabilities::default(), Implementation::default());
    let sink = NamespacedToolSink::new(server_name.to_owned(), tool_server_handle);
    let handler = McpClientHandler::new(client_config, sink);

    let service = match config {
        McpServerConfig::Stdio(Stdio { command, args, env }) => {
            let cmd = tokio::process::Command::new(command).configure(|cmd| {
                cmd.args(args).envs(env);
            });

            let child = TokioChildProcess::new(cmd).map_err(McpConnectError::spawn)?;
            tokio::time::timeout(TIMEOUT, handler.connect(child))
                .await
                .map_err(|_| McpConnectError::timeout(TIMEOUT))?
        },
        McpServerConfig::Sse(Sse { url, headers })
        | McpServerConfig::Http(Http { url, headers }) => {
            let custom_headers: HashMap<HeaderName, HeaderValue> = headers
                .iter()
                .filter_map(|(k, v)| Some((k.parse().ok()?, v.parse().ok()?)))
                .collect::<HashMap<_, _>>();
            let config = StreamableHttpClientTransportConfig::with_uri(url.to_owned())
                .custom_headers(custom_headers);
            let transport = StreamableHttpClientTransport::from_config(config);
            tokio::time::timeout(TIMEOUT, handler.connect(transport))
                .await
                .map_err(|_| McpConnectError::timeout(TIMEOUT))?
        },
    };

    match service {
        Ok(service) => {
            info!("Connected to mcp server: {:?}", service.peer().peer_info());
            Ok(service)
        },
        Err(err) => {
            warn!(error = ?err, "Failed to connect to mcp server");
            Err(McpConnectError::client(err))
        },
    }
}

#[derive(Debug, Error)]
enum McpConnectError {
    #[error("failed to start MCP stdio server process: {0}")]
    Spawn(#[source] std::io::Error),
    #[error("MCP connection timed out after {0:?}")]
    Timeout(std::time::Duration),
    #[error("MCP client error: {0}")]
    Client(#[source] Box<McpClientError>),
}

impl McpConnectError {
    fn spawn(err: std::io::Error) -> Self {
        Self::Spawn(err)
    }

    fn timeout(t: std::time::Duration) -> Self {
        Self::Timeout(t)
    }

    fn client(err: McpClientError) -> Self {
        Self::Client(Box::new(err))
    }
}
