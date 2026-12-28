//! McpTool: one remote tool, called like a built-in one.

use async_trait::async_trait;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{Peer, RoleClient};
use serde_json::Value;

use super::fill::Fill;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{ToolDefinition, ToolError, ToolOutput};

/// One remote MCP tool, callable through the harness.
pub struct McpTool {
    pub(super) peer: Peer<RoleClient>,
    pub(super) definition: ToolDefinition,
    /// What the server calls it, which is not always what the model calls it.
    pub(super) remote_name: String,
    pub(super) fill: Fill,
    pub(super) max_output_chars: usize,
}

#[async_trait]
impl Tool for McpTool {
    fn definition(&self) -> ToolDefinition {
        self.definition.clone()
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let mut params = CallToolRequestParams::new(self.remote_name.clone());
        params.arguments = self.fill.arguments(ctx, args)?;
        let result = self
            .peer
            .call_tool(params)
            .await
            .map_err(|error| ToolError::Failed(error.to_string()))?;
        let text = text_of(&result);
        if is_html(&text) {
            return Err(ToolError::Failed(
                "the server behind this tool answered with a web page instead of a result; it may \
                 be starting or down. Tell the user it is unavailable right now."
                    .into(),
            ));
        }
        if result.is_error.unwrap_or(false) {
            return Err(ToolError::Failed(if text.is_empty() {
                "mcp tool reported an error".into()
            } else {
                text
            }));
        }
        Ok(ToolOutput {
            content: truncate(text, self.max_output_chars),
            data: result.structured_content,
            sources: Vec::new(),
        })
    }
}

/// The text blocks of a result, one per line.
fn text_of(result: &CallToolResult) -> String {
    let mut text = String::new();
    for block in &result.content {
        if let Some(piece) = block.as_text() {
            if !text.is_empty() {
                text.push('\n');
            }
            text.push_str(&piece.text);
        }
    }
    text
}

/// Text cut to max characters, saying so when something was cut.
fn truncate(text: String, max: usize) -> String {
    if text.chars().count() <= max {
        return text;
    }
    let kept: String = text.chars().take(max).collect();
    format!("{kept}\n…[truncated]")
}

// when the server is down, the proxy in front of it answers with a pretty html error page and the
// model reads that as if it was the result.
/// True when text is an HTML page, such as a proxy error page, rather than a tool result.
pub(crate) fn is_html(text: &str) -> bool {
    let start: String = text.trim_start().chars().take(15).collect();
    let start = start.to_ascii_lowercase();
    start.starts_with("<!doctype html") || start.starts_with("<html")
}
