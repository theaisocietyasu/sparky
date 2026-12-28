//! The MCP servers: one name each, and risks only for tools they expose.

use std::collections::BTreeSet;

use super::ensure;
use crate::core::config::{ConfigError, Mcp, McpServer};

/// Rejects two servers with one name, and a risk pinned on a tool that is not there.
pub(super) fn validate(mcp: &Mcp) -> Result<(), ConfigError> {
    let mut names = BTreeSet::new();
    for server in &mcp.servers {
        validate_risks(server)?;
        ensure(
            names.insert(server.name.as_str()),
            format!("mcp.servers has two servers named {:?}", server.name),
        )?;
    }
    Ok(())
}

/// A pinned risk must name a tool the server entry exposes. No list of tools exposes them all.
fn validate_risks(server: &McpServer) -> Result<(), ConfigError> {
    if server.tools.is_empty() {
        return Ok(());
    }
    for tool in server.risks.keys() {
        ensure(
            server.tools.contains(tool),
            format!(
                "mcp server {} pins a risk for {tool}, which is not in its tools",
                server.name
            ),
        )?;
    }
    Ok(())
}
