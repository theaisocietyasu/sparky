//! One open connection to an MCP server and the tools it listed.

use rmcp::ServiceExt;
use rmcp::model::Tool as RemoteTool;
use rmcp::service::{Peer, RoleClient};
use rmcp::transport::StreamableHttpClientTransport;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;

/// An open session: who to call, and what the server offers.
pub(super) struct Session {
    /// The server, for calling a tool later.
    pub(super) peer: Peer<RoleClient>,
    /// The tools it listed when we connected.
    pub(super) tools: Vec<RemoteTool>,
}

/// Opens a Streamable-HTTP session and lists the server's tools.
pub(super) async fn open_session(
    config: StreamableHttpClientTransportConfig,
) -> Result<Session, String> {
    let transport = StreamableHttpClientTransport::from_config(config);
    let service = ()
        .serve(transport)
        .await
        .map_err(|error| format!("opening the MCP session: {error}"))?;
    let peer = service.peer().clone();
    tokio::spawn(async move {
        if let Err(error) = service.waiting().await {
            tracing::warn!(%error, "mcp connection ended");
        }
    });
    let tools = peer
        .list_all_tools()
        .await
        .map_err(|error| format!("listing the MCP tools: {error}"))?;
    Ok(Session { peer, tools })
}

/// Whether the config lets a tool in. An empty list lets every tool in.
pub(super) fn is_allowed(name: &str, allow: &[String]) -> bool {
    allow.is_empty() || allow.iter().any(|allowed| allowed == name)
}
