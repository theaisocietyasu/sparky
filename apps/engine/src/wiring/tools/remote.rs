//! Tools another server offers over MCP: the servers in the config, and Platform.

use secrecy::ExposeSecret;

use super::Registry;
use crate::core::config::Config;
use crate::runtime::tools::mcp::{self, McpLimits, PlatformServer};

/// Adds the tools of every configured MCP server. One that does not answer fails the boot.
pub(super) async fn add_servers(config: &Config, registry: &mut Registry) -> anyhow::Result<()> {
    for server in config.mcp.resolved_servers() {
        let limits = McpLimits {
            required_props_only: server
                .required_props_only
                .unwrap_or(config.mcp.required_props_only),
            tool_timeout_secs: server.tool_timeout_secs,
            ..McpLimits::from(&config.mcp)
        };
        let remote = mcp::connect(&server.url, &server.tools, &server.risks, &limits)
            .await
            .map_err(|error| {
                anyhow::anyhow!("mcp server {} at {}: {error}", server.name, server.url)
            })?;
        registry.add_remote(&server.name, &server.url, remote);
    }
    Ok(())
}

/// Adds the tools Platform offers, when its MCP endpoint and our token are set.
pub(super) async fn add_platform(config: &Config, registry: &mut Registry) -> anyhow::Result<()> {
    let platform = &config.platform;
    let (Some(url), Some(token)) = (platform.mcp_endpoint(), &platform.token) else {
        return Ok(());
    };
    let server = PlatformServer {
        url,
        token: token.expose_secret(),
        allow: &platform.mcp_tools,
        private: &platform.mcp_private,
        skip: &platform.mcp_skip,
    };
    let remote = mcp::connect_platform(server, &McpLimits::from(&config.mcp))
        .await
        .map_err(|error| anyhow::anyhow!("platform mcp at {url}: {error}"))?;
    registry.add_remote("platform", url, remote);
    Ok(())
}
