//! Any MCP server from the config: its tools under their own names.

use std::collections::BTreeMap;
use std::sync::Arc;

use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;

use super::fill::Fill;
use super::limits::McpLimits;
use super::risk::{pinned_risk, unoffered};
use super::schema::{model_description, model_schema};
use super::session::{is_allowed, open_session};
use super::tool::McpTool;
use crate::core::traits::tools::Tool;
use crate::core::types::tools::{RiskClass, ToolDefinition};

/// Connects to a Streamable-HTTP MCP server and wraps its tools.
pub async fn connect(
    url: &str,
    allow: &[String],
    risks: &BTreeMap<String, RiskClass>,
    limits: &McpLimits,
) -> Result<Vec<Arc<dyn Tool>>, String> {
    let session = open_session(StreamableHttpClientTransportConfig::with_uri(url)).await?;
    let offered: Vec<String> = session
        .tools
        .iter()
        .map(|tool| tool.name.to_string())
        .collect();
    let missing = unoffered(risks, &offered);
    if !missing.is_empty() {
        return Err(format!(
            "risks pin tools the server does not list: {}",
            missing.join(", ")
        ));
    }

    let mut tools: Vec<Arc<dyn Tool>> = Vec::new();
    for remote in session.tools {
        let name = remote.name.to_string();
        if !is_allowed(&name, allow) {
            continue;
        }
        let definition = ToolDefinition {
            name: name.clone(),
            description: model_description(&remote, limits),
            parameters: model_schema((*remote.input_schema).clone(), limits),
            risk: pinned_risk(&name, risks),
            private: false,
            sequential: true,
            timeout_secs: limits.tool_timeout_secs,
        };
        tools.push(Arc::new(McpTool {
            peer: session.peer.clone(),
            definition,
            remote_name: name,
            fill: Fill::default(),
            max_output_chars: limits.max_output_chars,
        }));
    }
    Ok(tools)
}
