//! Construct concrete adapters, hand them to the harness, build the router, serve.
//!
//! Knowledge and live queries are the platform's. Conversations, memories and pending actions
//! are in the SQLite file. Everything past Stores sees traits alone.

// this is the only place that knows which real thing sits behind each trait. the agent just says
// "i need a ConversationStore" and here we decide its sqlite. so tests can hand in fakes, and
// swapping something out means changing it here and nowhere else.

mod agent;
mod background;
mod boot;
mod http;
mod platform;
mod prompt;
mod shutdown;
mod store;
pub(crate) mod tools;
mod trace;

use std::sync::Arc;
use std::time::Duration;

use tokio::net::TcpListener;

use crate::core::config::Config;
use crate::core::traits::trace::TraceSink;
use crate::routes::admin;
use crate::runtime::harness::agent::Agent;

use self::store::Stores;
use self::tools::{Personal, build_tools};

// read this one top to bottom and you know how sparky is built: model, stores, tools, prompt,
// agent, background loop, http.
/// Serves until shutdown.
pub async fn serve(config: Config) -> anyhow::Result<()> {
    let model = agent::chat_model(&config)?;
    boot::ensure_slot_fits(&config).await?;
    let trace = trace::trace(&config)?;

    // better to not start at all than to start broken and find out from a student.
    // Every configured dependency must be reachable at boot.
    let stores = store::open_stores(&config, platform::platform(&config)?).await?;
    let sandbox = tools::sandbox(&config).await?;
    let personal = personal(&config, &stores, &trace);
    let queries = Arc::clone(&stores.queries);
    let registry = build_tools(&config, queries, sandbox.clone(), personal).await?;
    let sources = registry.sources.clone();

    let system_prompt = config.system_prompt(prompt::SYSTEM_PROMPT)?;
    boot::ensure_prompt_fits(&config, &system_prompt, &registry)?;

    let home = agent::home_rules(&config, &model);
    let agent = agent::build_agent(
        &config,
        system_prompt,
        model,
        trace,
        &stores,
        sandbox.clone(),
        registry,
    )?;
    restore_admin_changes(&config, &stores, &agent).await?;
    background::start(&config, &agent, &stores, sources);

    let router = http::http_router(&config, &agent, &stores, sandbox, home)?;
    let listener = TcpListener::bind(&config.app.http_addr).await?;
    tracing::info!(addr = %config.app.http_addr, "listening");
    let grace = Duration::from_secs(config.http.shutdown_grace_secs);
    shutdown::serve_until_shutdown(listener, router, grace).await
}

/// The stores that hold what belongs to one student, for the tools that read and write them.
fn personal(config: &Config, stores: &Stores, trace: &Arc<dyn TraceSink>) -> Personal {
    let memory = (Arc::clone(&stores.memory), Arc::clone(trace));
    let nudges = stores.nudges.clone();
    Personal {
        canvas: stores.canvas.clone(),
        reminders: stores.reminders.clone(),
        memory: config.memory.tools.then_some(memory),
        chats: Some(Arc::clone(&stores.conversations)),
        pages: stores.discovery.clone(),
        nudges: nudges.map(|store| (store, background::nudge_defaults(config))),
    }
}

/// Plays back what moderators changed before the last restart.
async fn restore_admin_changes(
    config: &Config,
    stores: &Stores,
    agent: &Agent,
) -> anyhow::Result<()> {
    let restored = admin::restore(stores.admin.as_ref(), &config.tenant(), agent)
        .await
        .map_err(|error| anyhow::anyhow!("admin changes: {error}"))?;
    tracing::info!(restored, "admin changes applied");
    Ok(())
}
