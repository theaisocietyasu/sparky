//! The platform MCP server: tools named platform_<name>, with the risk the server declares.

use std::sync::Arc;

use rmcp::model::Tool as RemoteTool;
use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;

use super::fill::Fill;
use super::limits::McpLimits;
use super::risk::platform_risk;
use super::schema::{model_description, model_schema};
use super::session::{is_allowed, open_session};
use super::tool::McpTool;
use crate::core::traits::tools::Tool;
use crate::core::types::tools::{RiskClass, ToolDefinition};

/// Prefix of the model-facing name of every platform tool.
pub const PLATFORM_PREFIX: &str = "platform_";

/// Sentence the platform appends to the description of a tool that takes confirm.
const CONFIRM_NOTE: &str = " Runs only with confirm=true";

/// Where the platform server is and which of its tools we take.
#[derive(Debug, Clone, Copy)]
pub struct PlatformServer<'a> {
    /// Address of the MCP endpoint.
    pub url: &'a str,
    /// Machine token. The server lists only the tools this token may call.
    pub token: &'a str,
    /// Remote names to register. Empty registers every one.
    pub allow: &'a [String],
    /// Name prefixes of the tools that read one member's own data.
    pub private: &'a [String],
    /// Name prefixes of the tools that are never registered.
    pub skip: &'a [String],
}

/// Connects to the platform MCP server with its machine token and wraps the tools the token allows.
///
/// A tool that takes confirm loses it from the schema; Policy confirms with the member, and the
/// call sends confirm=true. A private tool reads one member's data: a read is ReadAuthenticated,
/// it runs only in a direct message, and it loses discord_id from the schema and gets the caller.
pub async fn connect_platform(
    server: PlatformServer<'_>,
    limits: &McpLimits,
) -> Result<Vec<Arc<dyn Tool>>, String> {
    let config =
        StreamableHttpClientTransportConfig::with_uri(server.url).auth_header(server.token);
    let session = open_session(config).await?;

    let mut tools: Vec<Arc<dyn Tool>> = Vec::new();
    for remote in session.tools {
        let name = remote.name.to_string();
        if !is_allowed(&name, server.allow) || starts_with_any(&name, server.skip) {
            continue;
        }
        let private = starts_with_any(&name, server.private);
        let mut schema = (*remote.input_schema).clone();
        let fill = Fill::take_from(&mut schema, private);
        let definition = ToolDefinition {
            name: platform_name(&name),
            description: platform_description(&remote, limits),
            parameters: model_schema(schema, limits),
            risk: declared_risk(&remote, private),
            private: false,
            sequential: true,
            timeout_secs: limits.tool_timeout_secs,
        };
        tools.push(Arc::new(McpTool {
            peer: session.peer.clone(),
            definition,
            remote_name: name,
            fill,
            max_output_chars: limits.max_output_chars,
        }));
    }
    Ok(tools)
}

/// Model-facing name of a platform tool: the prefix, then the remote name with dots as underscores.
pub fn platform_name(remote: &str) -> String {
    format!("{PLATFORM_PREFIX}{}", remote.replace('.', "_"))
}

/// Whether a remote tool name starts with one of the non-empty prefixes.
pub fn starts_with_any(remote: &str, prefixes: &[String]) -> bool {
    prefixes
        .iter()
        .any(|prefix| !prefix.is_empty() && remote.starts_with(prefix.as_str()))
}

/// The risk the server declares, raised when a public read turns out to be somebody's own data.
fn declared_risk(remote: &RemoteTool, private: bool) -> RiskClass {
    let hints = remote.annotations.as_ref();
    let risk = platform_risk(
        hints.and_then(|hints| hints.read_only_hint),
        hints.and_then(|hints| hints.destructive_hint),
    );
    if private && risk == RiskClass::ReadPublic {
        RiskClass::ReadAuthenticated
    } else {
        risk
    }
}

/// The trimmed description, without the note about an argument the model never sees.
fn platform_description(remote: &RemoteTool, limits: &McpLimits) -> String {
    let mut description = model_description(remote, limits);
    if let Some(at) = description.find(CONFIRM_NOTE) {
        description.truncate(at);
    }
    description
}
