//! The tool set: search, sandbox, MCP servers, and the enabled integrations.

// every tool sparky has gets added here, and each one can be switched off by name in the config.
//
// registry       the set being built, and which names stay out
// remote         tools another server offers us over mcp
// integrations   the ones we build here, each with its own switch
// sandbox        where run_sandbox runs its code

mod integrations;
mod registry;
mod remote;
mod sandbox;

use std::sync::Arc;

use crate::core::config::Config;
use crate::core::traits::knowledge::query::SourceQueries;
use crate::core::traits::tools::Tool;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::runtime::tools::knowledge::search::Search;
use crate::runtime::tools::sandbox::{SandboxTool, Wording as SandboxWording};

pub(crate) use integrations::Personal;
pub(crate) use registry::Registry;
pub(super) use sandbox::sandbox;

/// Every tool the model may call, with tools.disabled left out.
pub(crate) async fn build_tools(
    config: &Config,
    queries: Arc<dyn SourceQueries>,
    sandbox: Option<Arc<dyn Sandbox>>,
    personal: Personal,
) -> anyhow::Result<Registry> {
    let mut registry = Registry::new(&config.tools.disabled);
    if config.tools.search {
        registry.add(search_tool(config, queries).await?);
    }
    if let Some(sandbox) = sandbox {
        add_sandbox(config, sandbox, &mut registry);
    }
    remote::add_servers(config, &mut registry).await?;
    remote::add_platform(config, &mut registry).await?;
    integrations::add_all(config, &personal, &mut registry)?;
    tracing::info!(tools = ?registry.tools, "tool set");
    Ok(registry)
}

/// The search tool, as Platform describes it.
async fn search_tool(
    config: &Config,
    queries: Arc<dyn SourceQueries>,
) -> anyhow::Result<Arc<dyn Tool>> {
    let spec = queries
        .spec()
        .await
        .map_err(|error| anyhow::anyhow!("search tool: {error}"))?;
    tracing::info!("search tool registered");
    let timeout_secs = config.query.timeout_secs;
    Ok(Arc::new(Search::new(queries, spec, timeout_secs)))
}

/// Adds run_sandbox over the sandbox that is running.
fn add_sandbox(config: &Config, sandbox: Arc<dyn Sandbox>, registry: &mut Registry) {
    let wording = SandboxWording::from(&config.sandbox);
    let tool = SandboxTool::new(sandbox, config.sandbox.risk, wording);
    if registry.add(Arc::new(tool)) {
        tracing::info!(
            runtime = %config.sandbox.runtime,
            image = %config.sandbox.image,
            "sandbox registered"
        );
    }
}
