//! The tool set: search, sandbox, MCP servers, and the enabled integrations.

use std::sync::Arc;
use std::time::Duration;

use chrono::FixedOffset;

use secrecy::ExposeSecret;

use crate::core::config::{Config, WASM_RUNTIME};
use crate::core::traits::conversation::ConversationStore;
use crate::core::traits::knowledge::discovery::Discovery;
use crate::core::traits::knowledge::query::SourceQueries;
use crate::core::traits::memory::MemoryStore;
use crate::core::traits::nudge::NudgeStore;
use crate::core::traits::reminder::ReminderStore;
use crate::core::traits::tools::Tool;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::traits::tools::upcoming::UpcomingSource;
use crate::core::traits::trace::TraceSink;
use crate::core::types::nudge::NudgePrefs;
use crate::core::types::tools::sandbox::Limits as SandboxLimits;
use crate::runtime::harness::tools::ToolSet;
use crate::runtime::tools::account::canvas;
use crate::runtime::tools::knowledge::search::Search;
use crate::runtime::tools::mcp::{self, McpLimits, PlatformServer};
use crate::runtime::tools::memory::{self, MemoryRules, MemoryTasks};
use crate::runtime::tools::remind::{self, RemindRules};
use crate::runtime::tools::sandbox::{
    ContainerSandbox, SandboxTool, WasmLimits, WasmSandbox, Wording as SandboxWording,
    reap_sessions,
};
use crate::runtime::tools::settings::{self, SettingsStores};
use crate::runtime::tools::upcoming::{UpcomingTool, Window as UpcomingWindow};
use crate::runtime::tools::{Built, calculate, chats, page, papers, wiki};

/// Builds the tools and upcoming sources of one integration, or says why it could not.
type Build<'a> = Box<dyn FnOnce() -> Result<Built, String> + 'a>;

/// One integration: its name, whether it is enabled, and how its tools are built.
type Integration<'a> = (&'static str, bool, Build<'a>);

/// The per-student stores the account tools read: Canvas links, reminders, and memories with their trace.
#[derive(Default)]
pub(crate) struct Personal {
    /// Canvas calendar feed links.
    pub canvas: Option<Arc<dyn CanvasFeeds>>,
    /// Reminders and notifications.
    pub reminders: Option<Arc<dyn ReminderStore>>,
    /// Memories and the trace their writes report on.
    pub memory: Option<(Arc<dyn MemoryStore>, Arc<dyn TraceSink>)>,
    /// Conversations in the local file, for the chat search.
    pub chats: Option<Arc<dyn ConversationStore>>,
    /// Where read_page suggests the pages it reads.
    pub pages: Option<Arc<dyn Discovery>>,
    /// Nudge settings and their defaults, for the settings tool.
    pub nudges: Option<(Arc<dyn NudgeStore>, NudgePrefs)>,
}

// every tool sparky has gets added here, and each one can be switched off by name in the config.
// an integration also says if it has dates, and then it shows up in "upcoming" too.
/// Every tool the model may call, with tools.disabled removed at registration.
pub(crate) async fn build_tools(
    config: &Config,
    queries: Arc<dyn SourceQueries>,
    sandbox: Option<Arc<dyn Sandbox>>,
    personal: Personal,
) -> anyhow::Result<(ToolSet, Vec<String>, Vec<Arc<dyn UpcomingSource>>)> {
    let disabled = |name: &str| config.tools.disabled.iter().any(|off| off == name);
    let mut tools = ToolSet::new();
    let mut mcp_names = Vec::new();
    if config.tools.search {
        let tool = search_tool(config, queries).await?;
        if !disabled(&tool.definition().name) {
            tools = tools.with(tool);
        }
    }
    if let Some(sandbox) = sandbox {
        let tool: Arc<dyn Tool> = Arc::new(SandboxTool::new(
            sandbox,
            config.sandbox.risk,
            SandboxWording::from(&config.sandbox),
        ));
        if !disabled(&tool.definition().name) {
            tracing::info!(
                runtime = %config.sandbox.runtime,
                image = %config.sandbox.image,
                "sandbox registered"
            );
            tools = tools.with(tool);
        }
    }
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
        let mut registered = 0;
        for tool in remote {
            if disabled(&tool.definition().name) {
                continue;
            }
            mcp_names.push(tool.definition().name);
            tools = tools.with(tool);
            registered += 1;
        }
        tracing::info!(
            server = %server.name,
            url = %server.url,
            count = registered,
            "mcp tools registered"
        );
    }
    if let (Some(url), Some(token)) = (
        config.platform.mcp_endpoint(),
        config.platform.token.as_ref(),
    ) {
        let server = PlatformServer {
            url,
            token: token.expose_secret(),
            allow: &config.platform.mcp_tools,
            private: &config.platform.mcp_private,
            skip: &config.platform.mcp_skip,
        };
        let remote = mcp::connect_platform(server, &McpLimits::from(&config.mcp))
            .await
            .map_err(|error| anyhow::anyhow!("platform mcp at {url}: {error}"))?;
        let mut registered = 0;
        for tool in remote {
            if disabled(&tool.definition().name) {
                continue;
            }
            mcp_names.push(tool.definition().name);
            tools = tools.with(tool);
            registered += 1;
        }
        tracing::info!(url = %url, count = registered, "platform mcp tools registered");
    }
    let mut personal = personal;
    if config.settings.enabled {
        let stores = settings_stores(config, personal.canvas.as_ref(), personal.nudges.take());
        tools = register(tools, settings::tools(stores), &disabled, "settings");
    }
    let mut sources: Vec<Arc<dyn UpcomingSource>> = Vec::new();
    for (integration, enabled, build) in integrations(config, personal) {
        if !enabled {
            continue;
        }
        let built = build().map_err(|error| anyhow::anyhow!("{integration}: {error}"))?;
        sources.extend(built.upcoming);
        tools = register(tools, built.tools, &disabled, integration);
    }
    sources.retain(|source| !disabled(source.tool()));
    if let Some(tool) = upcoming(config, sources.clone())? {
        tools = register(tools, vec![tool], &disabled, "upcoming");
    }
    tracing::info!(tools = ?tools, "tool set");
    Ok((tools, mcp_names, sources))
}

/// The upcoming tool over the sources, when it is on and has at least one source.
fn upcoming(
    config: &Config,
    sources: Vec<Arc<dyn UpcomingSource>>,
) -> anyhow::Result<Option<Arc<dyn Tool>>> {
    if !config.upcoming.enabled || sources.is_empty() {
        return Ok(None);
    }
    let offset = FixedOffset::east_opt(config.prompt.utc_offset_hours * 3600)
        .ok_or_else(|| anyhow::anyhow!("prompt.utc_offset_hours is out of range"))?;
    let window = UpcomingWindow {
        default_days: config.upcoming.default_days,
        max_days: config.upcoming.max_days,
        max_items: config.upcoming.max_items,
    };
    let labels: Vec<&str> = sources.iter().map(|source| source.label()).collect();
    tracing::info!(sources = %labels.join(", "), "upcoming sources");
    Ok(Some(Arc::new(UpcomingTool::new(sources, window, offset))))
}

/// Every integration that adds tools, in registration order.
fn integrations(config: &Config, personal: Personal) -> Vec<Integration<'_>> {
    let Personal {
        canvas: canvas_feeds,
        reminders,
        memory,
        chats,
        pages,
        nudges: _,
    } = personal;
    let mut all: Vec<Integration<'_>> = Vec::new();
    all.extend::<[Integration<'_>; 8]>([
        (
            "memory",
            memory.is_some(),
            Box::new(move || {
                let Some((store, trace)) = memory else {
                    return Ok(Built::default());
                };
                let rules = MemoryRules::new(&config.memory, config.prompt.utc_offset_hours);
                Ok(Built {
                    tools: memory::tools(&store, &trace, rules),
                    upcoming: vec![Arc::new(MemoryTasks::new(store))],
                })
            }),
        ),
        (
            "reminders",
            config.reminders.enabled && reminders.is_some(),
            Box::new(move || {
                let Some(store) = reminders else {
                    return Ok(Built::default());
                };
                let offset = FixedOffset::east_opt(config.prompt.utc_offset_hours * 3600)
                    .ok_or("prompt.utc_offset_hours is out of range")?;
                let rules = RemindRules {
                    max_chars: config.reminders.max_chars,
                    max_days_ahead: config.reminders.max_days_ahead,
                    offset,
                };
                Ok(remind::tools(&store, rules))
            }),
        ),
        (
            "canvas",
            config.canvas.enabled && canvas_feeds.is_some(),
            Box::new(move || match canvas_feeds {
                Some(feeds) => canvas::tools(&config.canvas, feeds, config.prompt.utc_offset_hours),
                None => Ok(Built::default()),
            }),
        ),
        (
            "papers",
            config.papers.enabled,
            Box::new(move || papers::tools(&config.papers).map(Built::from)),
        ),
        (
            "search_chats",
            config.chat_search.enabled && chats.is_some(),
            Box::new(move || {
                Ok(chats.map_or_default(|store| {
                    Built::from(chats::tools(store, config.chat_search.max_hits))
                }))
            }),
        ),
        (
            "calculate",
            config.calculate.enabled,
            Box::new(move || calculate::tools(config.prompt.utc_offset_hours).map(Built::from)),
        ),
        (
            "read_page",
            config.read_page.enabled,
            Box::new(move || Ok(Built::from(page::tools(&config.read_page, pages)))),
        ),
        (
            "wikipedia",
            config.wikipedia.enabled,
            Box::new(move || wiki::tools(&config.wikipedia).map(Built::from)),
        ),
    ]);
    all
}

/// What the settings tools read and change: check-ins and the Canvas link.
fn settings_stores(
    config: &Config,
    canvas: Option<&Arc<dyn CanvasFeeds>>,
    nudges: Option<(Arc<dyn NudgeStore>, NudgePrefs)>,
) -> SettingsStores {
    SettingsStores {
        nudge_defaults: nudges.as_ref().map(|(_, defaults)| defaults.clone()),
        nudges: nudges.map(|(store, _)| store),
        canvas: canvas.filter(|_| config.canvas.enabled).cloned(),
    }
}

/// Adds each built tool that is not disabled to the set, logging how many an integration added.
fn register(
    mut tools: ToolSet,
    built: Vec<Arc<dyn Tool>>,
    disabled: &dyn Fn(&str) -> bool,
    integration: &str,
) -> ToolSet {
    let mut count = 0;
    for tool in built {
        if disabled(&tool.definition().name) {
            continue;
        }
        tools = tools.with(tool);
        count += 1;
    }
    tracing::info!(integration, count, "tools registered");
    tools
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
    Ok(Arc::new(Search::new(
        queries,
        spec,
        config.query.timeout_secs,
    )))
}

/// The sandbox, when it is enabled and its runtime answers. Starts the session sweeper.
pub(super) async fn sandbox(config: &Config) -> anyhow::Result<Option<Arc<dyn Sandbox>>> {
    if !config.sandbox.enabled {
        return Ok(None);
    }
    if config.sandbox.runtime == WASM_RUNTIME {
        return wasm_sandbox(config).await;
    }
    let sandbox = ContainerSandbox::new(SandboxLimits::from(&config.sandbox));
    if let Err(error) = sandbox.probe().await {
        if config.sandbox.required {
            anyhow::bail!(
                "sandbox.enabled is on but the container runtime is unreachable: {error}. \
                 Give the engine a runtime, or set sandbox.required = false to run without it."
            );
        }
        tracing::warn!(%error, "the container runtime is unreachable; run_sandbox is not offered");
        return Ok(None);
    }
    // The sweep interval is the idle budget: a session lives at most twice it.
    let every = Duration::from_secs(config.sandbox.session_idle_secs.max(1));
    // Session containers a previous engine left running are nobody's to reap but this one's.
    sandbox.remove_orphans().await;
    tokio::spawn(reap_sessions(sandbox.clone(), every));
    Ok(Some(Arc::new(sandbox)))
}

/// The wasm sandbox, when its packages are in place. The child it runs is this engine binary.
async fn wasm_sandbox(config: &Config) -> anyhow::Result<Option<Arc<dyn Sandbox>>> {
    let program = std::env::current_exe()?;
    let sandbox = WasmSandbox::new(WasmLimits::from(&config.sandbox), program);
    if let Err(error) = sandbox.probe().await {
        if config.sandbox.required {
            anyhow::bail!(
                "sandbox.runtime is wasm but its packages are missing: {error}. \
                 Put them in sandbox.wasm_packages, or set sandbox.required = false."
            );
        }
        tracing::warn!(%error, "the wasm packages are missing; run_sandbox is not offered");
        return Ok(None);
    }
    Ok(Some(Arc::new(sandbox)))
}
