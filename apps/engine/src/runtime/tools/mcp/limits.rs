//! McpLimits: how much of a remote tool the model gets to read.

use crate::core::config::Mcp;

/// Limits applied to the tools of one MCP server.
#[derive(Debug, Clone)]
pub struct McpLimits {
    /// Longest tool result handed back to the model.
    pub max_output_chars: usize,
    /// Longest per-property description kept in a schema.
    pub max_schema_description_chars: usize,
    /// Longest tool description kept.
    pub max_tool_description_chars: usize,
    /// Show the model only the required properties of each tool.
    pub required_props_only: bool,
    /// Per-tool timeout for this server, overriding the default of the agent.
    pub tool_timeout_secs: Option<u64>,
}

impl Default for McpLimits {
    fn default() -> Self {
        Self::from(&Mcp::default())
    }
}

impl From<&Mcp> for McpLimits {
    /// Server-level limits, before the overrides of a single server.
    fn from(config: &Mcp) -> Self {
        Self {
            max_output_chars: config.max_output_chars,
            max_schema_description_chars: config.max_schema_description_chars,
            max_tool_description_chars: config.max_tool_description_chars,
            required_props_only: config.required_props_only,
            tool_timeout_secs: None,
        }
    }
}
