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
pub async fn serve(config: Config) -> anyhow::Result<()> {
    let chat_client = rig_openai::client(&config.model.base_url, &config.model.api_key)
        .map_err(|error| anyhow::anyhow!("model client: {error}"))?;
    let chat = Arc::new(RigChat::new(
        chat_client,
        &config.model.name,
        config.model.additional_params()?,
    ));
    fits_the_slot(&config).await?;
    let model: Arc<dyn ModelProvider> = if config.agent.model_slots == 0 {
        chat
    } else {
        Arc::new(Limited::new(
            chat,
            config.agent.model_slots,
            Duration::from_secs(config.agent.model_queue_wait_secs),
        ))
    };

    let trace: Arc<dyn TraceSink> =
        Arc::new(Fanout::new(trace_sink(&config)?).with_style(config.agent.progress_style()));

    // better to not start at all than to start broken and find out from a student.
    // Every configured dependency must be reachable at boot.
    let stores = store::stores(&config, platform::platform(&config)?).await?;
    let sandbox = sandbox(&config).await?;
    let (tools, mcp_names, upcoming) = build_tools(
        &config,
        Arc::clone(&stores.queries),
        sandbox.clone(),
        Personal {
            canvas: stores.canvas.clone(),
            reminders: stores.reminders.clone(),
            memory: memory_tools(&config, &stores, &trace),
            chats: Some(Arc::clone(&stores.conversations)),
            pages: stores.discovery.clone(),
            nudges: stores
                .nudges
                .clone()
                .map(|store| (store, background::defaults(&config))),
        },
    )
    .await?;
    // Measured at boot with every tool offered, which is the largest the section ever gets.
    let definitions = tools.definitions();
    let capabilities = capability::render(&capability::from_definitions(&definitions, &mcp_names));
    fits_the_prompt(&config, &tools, &capabilities)?;
    let system_prompt = config.system_prompt(SYSTEM_PROMPT)?;
    fits_the_sections(&config, &system_prompt, &capabilities, &tools)?;
    // The tool names the guardrail keeps out of answers.
    let tool_names: Vec<String> = definitions
        .iter()
        .map(|definition| definition.name.clone())
        .collect();

    let agent_cfg = agent_config(&config);

    let home = home_rules(&config, &model);
    let grounding = grounding(&config, &model);
    let deps = AgentDeps {
        compactor: compactor(&config, &model),
        guardrail: guardrail(&config, &tool_names),
        model,
        tools,
        policy: Arc::new(RiskPolicy::from(&config.policy)),
        trace,
        conversations: Some(Arc::clone(&stores.conversations)),
        memory: Some(Arc::clone(&stores.memory)),
        confirmations: Some(Arc::clone(&stores.confirmations)),
        sandbox: sandbox.clone(),
        files: Some(Arc::new(
            HttpFiles::new(config.agent.file_hosts.clone(), config.agent.max_file_bytes)
                .map_err(|error| anyhow::anyhow!("attachments: {error}"))?,
        ) as Arc<dyn FileSource>),
    };
    let mut agent = Agent::new(deps, agent_cfg, system_prompt)
        .with_prompt_text(PromptText::from(&config.prompt))
        .with_mcp_names(mcp_names);
    if let Some(grounding) = grounding {
        agent = agent.with_grounding(grounding);
    }
    if let Some(admin) = &stores.admin {
        let tenant = config.discord.guild_id.to_string();
        let restored = crate::routes::admin::restore(admin.as_ref(), &tenant, &agent)
            .await
            .map_err(|error| anyhow::anyhow!("admin changes: {error}"))?;
        tracing::info!(restored, "admin changes applied");
    }

    background::start(&config, &agent, &stores, upcoming)?;
    let router = http_router(&config, agent, stores, sandbox, home)?;

    let listener = tokio::net::TcpListener::bind(&config.app.http_addr).await?;
    tracing::info!(addr = %config.app.http_addr, "listening");
    until_shutdown(
        listener,
        router,
        Duration::from_secs(config.http.shutdown_grace_secs),
    )
    .await
}

/// The store and trace the memory tools write to, when memory.tools is on.
fn memory_tools(
    config: &Config,
    stores: &Stores,
    trace: &Arc<dyn TraceSink>,
) -> Option<(Arc<dyn MemoryStore>, Arc<dyn TraceSink>)> {
    if !config.memory.tools {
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
