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
mod store;
pub(crate) mod tools;

use std::sync::Arc;
use std::time::Duration;

use crate::core::config::Config;
use crate::core::traits::admin::AdminStore;
use crate::core::traits::conversation::ConversationStore;
use crate::core::traits::health::Probe;
use crate::core::traits::knowledge::discovery::Discovery;
use crate::core::traits::knowledge::query::SourceQueries;
use crate::core::traits::memory::MemoryStore;
use crate::core::traits::model::ModelProvider;
use crate::core::traits::nudge::NudgeStore;
use crate::core::traits::reminder::ReminderStore;
use crate::core::traits::safety::confirmation::ConfirmationStore;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::core::traits::tools::files::FileSource;
use crate::core::traits::trace::TraceSink;
use crate::runtime::harness::agent::prompt::capability;
use crate::runtime::harness::agent::{Agent, AgentDeps, PromptText};
use crate::runtime::harness::safety::policy::RiskPolicy;
use crate::runtime::harness::trace::Fanout;
use crate::runtime::model::limit::Limited;
use crate::runtime::model::rig_openai::{self, RigChat};
use crate::runtime::tools::files::HttpFiles;

use self::agent::{agent_config, compactor, grounding, guardrail, home_rules, trace_sink};
use self::boot::{fits_the_prompt, fits_the_sections, fits_the_slot};
use self::http::http_router;
use self::prompt::SYSTEM_PROMPT;
use self::tools::{Personal, build_tools, sandbox};

/// Every store the harness, tools and routes read.
struct Stores {
    /// Platform search.
    queries: Arc<dyn SourceQueries>,
    /// Conversation history.
    conversations: Arc<dyn ConversationStore>,
    /// Cross-conversation memories.
    memory: Arc<dyn MemoryStore>,
    /// Actions waiting on approval.
    confirmations: Arc<dyn ConfirmationStore>,
    /// Canvas calendar feed links, when Canvas is on.
    canvas: Option<Arc<dyn CanvasFeeds>>,
    /// Reminders and notifications, when they are on.
    reminders: Option<Arc<dyn ReminderStore>>,
    /// Nudges, when reminders and nudges are on.
    nudges: Option<Arc<dyn NudgeStore>>,
    /// Admin changes.
    admin: Option<Arc<dyn AdminStore>>,
    /// Where pages read_page reads are suggested, when read_page.save_pages is on.
    discovery: Option<Arc<dyn Discovery>>,
    /// What readiness checks besides the model.
    probes: Vec<Arc<dyn Probe>>,
}

// read this one top to bottom and you know how sparky is built: model, stores, tools, prompt,
// agent, background loop, http.
/// Serves until shutdown.
pub async fn serve(cfg: Config) -> anyhow::Result<()> {
    let chat_client = rig_openai::client(&cfg.model.base_url, &cfg.model.api_key)
        .map_err(|e| anyhow::anyhow!("model client: {e}"))?;
    let chat = Arc::new(RigChat::new(
        chat_client,
        &cfg.model.name,
        cfg.model.additional_params()?,
    ));
    fits_the_slot(&cfg).await?;
    let model: Arc<dyn ModelProvider> = if cfg.agent.model_slots == 0 {
        chat
    } else {
        Arc::new(Limited::new(
            chat,
            cfg.agent.model_slots,
            Duration::from_secs(cfg.agent.model_queue_wait_secs),
        ))
    };

    let trace: Arc<dyn TraceSink> =
        Arc::new(Fanout::new(trace_sink(&cfg)?).with_style(cfg.agent.progress_style()));

    // better to not start at all than to start broken and find out from a student.
    // Every configured dependency must be reachable at boot.
    let stores = store::stores(&cfg, platform::platform(&cfg)?).await?;
    let sandbox = sandbox(&cfg).await?;
    let (tools, mcp_names, upcoming) = build_tools(
        &cfg,
        Arc::clone(&stores.queries),
        sandbox.clone(),
        Personal {
            canvas: stores.canvas.clone(),
            reminders: stores.reminders.clone(),
            memory: memory_tools(&cfg, &stores, &trace),
            chats: Some(Arc::clone(&stores.conversations)),
            pages: stores.discovery.clone(),
            nudges: stores
                .nudges
                .clone()
                .map(|store| (store, background::defaults(&cfg))),
        },
    )
    .await?;
    // Measured at boot with every tool offered, which is the largest the section ever gets.
    let definitions = tools.definitions();
    let capabilities = capability::render(&capability::from_definitions(&definitions, &mcp_names));
    fits_the_prompt(&cfg, &tools, &capabilities)?;
    let system_prompt = cfg.system_prompt(SYSTEM_PROMPT)?;
    fits_the_sections(&cfg, &system_prompt, &capabilities, &tools)?;
    // The tool names the guardrail keeps out of answers.
    let tool_names: Vec<String> = definitions.iter().map(|d| d.name.clone()).collect();

    let agent_cfg = agent_config(&cfg);

    let home = home_rules(&cfg, &model);
    let grounding = grounding(&cfg, &model);
    let deps = AgentDeps {
        compactor: compactor(&cfg, &model),
        guardrail: guardrail(&cfg, &tool_names),
        model,
        tools,
        policy: Arc::new(RiskPolicy::from(&cfg.policy)),
        trace,
        conversations: Some(Arc::clone(&stores.conversations)),
        memory: Some(Arc::clone(&stores.memory)),
        confirmations: Some(Arc::clone(&stores.confirmations)),
        sandbox: sandbox.clone(),
        files: Some(Arc::new(
            HttpFiles::new(cfg.agent.file_hosts.clone(), cfg.agent.max_file_bytes)
                .map_err(|e| anyhow::anyhow!("attachments: {e}"))?,
        ) as Arc<dyn FileSource>),
    };
    let mut agent = Agent::new(deps, agent_cfg, system_prompt)
        .with_prompt_text(PromptText::from(&cfg.prompt))
        .with_mcp_names(mcp_names);
    if let Some(grounding) = grounding {
        agent = agent.with_grounding(grounding);
    }
    if let Some(admin) = &stores.admin {
        let tenant = cfg.discord.guild_id.to_string();
        let restored = crate::routes::admin::restore(admin.as_ref(), &tenant, &agent)
            .await
            .map_err(|e| anyhow::anyhow!("admin changes: {e}"))?;
        tracing::info!(restored, "admin changes applied");
    }

    background::start(&cfg, &agent, &stores, upcoming)?;
    let router = http_router(&cfg, agent, stores, sandbox, home)?;

    let listener = tokio::net::TcpListener::bind(&cfg.app.http_addr).await?;
    tracing::info!(addr = %cfg.app.http_addr, "listening");
    until_shutdown(
        listener,
        router,
        Duration::from_secs(cfg.http.shutdown_grace_secs),
    )
    .await
}

/// The store and trace the memory tools write to, when memory.tools is on.
fn memory_tools(
    cfg: &Config,
    stores: &Stores,
    trace: &Arc<dyn TraceSink>,
) -> Option<(Arc<dyn MemoryStore>, Arc<dyn TraceSink>)> {
    if !cfg.memory.tools {
        return None;
    }
    Some((Arc::clone(&stores.memory), Arc::clone(trace)))
}

// on a deploy we get told to stop. we take no new requests but let the running answers finish,
// for a limited time. without the limit one stuck request could block the deploy forever.
/// Serves until the shutdown signal, then gives in-flight requests grace to finish.
async fn until_shutdown(
    listener: tokio::net::TcpListener,
    router: axum::Router,
    grace: Duration,
) -> anyhow::Result<()> {
    let (signalled, wait) = tokio::sync::oneshot::channel();
    let server = axum::serve(listener, router).with_graceful_shutdown(async move {
        shutdown().await;
        // The receiver is gone only when the server has already stopped.
        let _ = signalled.send(());
    });
    // The grace period bounds how long in-flight requests may finish.
    tokio::select! {
        result = server => result?,
        () = expire(wait, grace) => {
            tracing::warn!(grace_secs = grace.as_secs(), "grace expired; dropping in-flight requests");
        }
    }
    Ok(())
}

/// Resolves grace after the shutdown signal, and never if it does not arrive.
async fn expire(wait: tokio::sync::oneshot::Receiver<()>, grace: Duration) {
    if wait.await.is_err() {
        std::future::pending::<()>().await;
    }
    tokio::time::sleep(grace).await;
}

/// Resolves on Ctrl-C or SIGTERM.
async fn shutdown() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "could not listen for ctrl-c");
            std::future::pending::<()>().await;
        }
    };
    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sig) => {
                sig.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "could not listen for SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {
        () = ctrl_c => {}
        () = terminate => {}
    }
    tracing::info!("shutting down");
}
