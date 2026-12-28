//! The HTTP surface: the state each group of routes reads, and the router over them.

// every group of routes gets its own small state with only what it needs. so the memory routes
// cant accidentally touch the sandbox.

use std::sync::Arc;
use std::time::Duration;

use super::{Stores, background};
use crate::core::config::Config;
use crate::core::traits::conversation::ConversationStore;
use crate::core::traits::identity::DiscordIdentity;
use crate::core::traits::memory::MemoryStore;
use crate::core::traits::nudge::NudgeStore;
use crate::core::traits::reminder::ReminderStore;
use crate::core::traits::safety::confirmation::ConfirmationStore;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::traits::trace::TraceReader;
use crate::core::types::admin::{AdminGuardrails, AdminLimits};
use crate::routes::Limits;
use crate::routes::admin::AdminState;
use crate::routes::canvas::CanvasState;
use crate::routes::chat::{ChatState, PastedFeeds, WebLists};
use crate::routes::health::HealthState;
use crate::routes::home::HomeRules;
use crate::routes::memories::MemoryState;
use crate::routes::notifications::NotificationState;
use crate::routes::rate_limit::RateLimiter;
use crate::routes::session::WebAuth;
use crate::routes::web::WebState;
use crate::runtime::harness::agent::Agent;
use crate::runtime::harness::trace::JsonlTraces;
use crate::stores::discord::DiscordOAuth;

/// What the chat routes need, gathered from the settings that describe it.
pub(super) fn chat_state(
    config: &Config,
    agent: Agent,
    conversations: Arc<dyn ConversationStore>,
    confirmations: Arc<dyn ConfirmationStore>,
    web: Option<WebAuth>,
    home: HomeRules,
    feeds: Option<Arc<dyn CanvasFeeds>>,
) -> ChatState {
    ChatState {
        confirmations: Some(confirmations),
        agent,
        conversations: Some(conversations),
        request_budget: Duration::from_secs(config.agent.request_timeout_secs),
        default_tenant: config.discord.guild_id.to_string(),
        max_images: config.agent.max_images,
        max_files: config.agent.max_files,
        max_file_bytes: config.agent.max_file_bytes,
        turns: Arc::new(tokio::sync::Semaphore::new(config.agent.max_turns.max(1))),
        turn_wait: Duration::from_secs(config.agent.turn_queue_wait_secs),
        attachments_only_input: config.prompt.attachments_only_input.clone(),
        service_token: config.engine.service_token.clone(),
        rate_limit: RateLimiter::new(config.http.rate_limit_per_min),
        web,
        web_lists: WebLists {
            conversations: config.web.conversation_list,
            turns: config.web.conversation_turns,
            title_chars: config.web.title_chars,
        },
        home,
        canvas: feeds
            .filter(|_| config.canvas.enabled)
            .map(|feeds| PastedFeeds {
                feeds,
                hosts: config.canvas.hosts.clone(),
                saved_line: config.canvas.saved_line.clone(),
                save_failed_line: config.canvas.save_failed_line.clone(),
            }),
    }
}

/// The session reader, when the web sign-in is on.
pub(super) fn web_auth(config: &Config) -> anyhow::Result<Option<WebAuth>> {
    if !config.web.enabled {
        return Ok(None);
    }
    let key = config.web.key()?;
    Ok(Some(WebAuth::new(
        &key,
        &config.web.cookie_name,
        config.web.site(),
    )))
}

/// The sign-in routes and the Discord client behind them, when the web sign-in is on.
pub(super) fn web_state(
    config: &Config,
    auth: Option<WebAuth>,
) -> anyhow::Result<Option<WebState>> {
    let Some(auth) = auth else {
        return Ok(None);
    };
    let client_id = config.web.discord_client_id.clone().unwrap_or_default();
    let secret = config
        .web
        .discord_client_secret
        .clone()
        .ok_or_else(|| anyhow::anyhow!("SPARKY_WEB__DISCORD_CLIENT_SECRET is not set"))?;
    let identity = DiscordOAuth::new(
        &config.web.discord_api,
        &client_id,
        secret,
        Duration::from_secs(config.web.timeout_secs),
    )
    .map_err(|error| anyhow::anyhow!("web sign-in: {error}"))?;
    tracing::info!(site = %config.web.site(), "web sign-in on");
    Ok(Some(WebState {
        identity: Arc::new(identity) as Arc<dyn DiscordIdentity>,
        auth,
        client_id,
        authorize_url: config.web.discord_authorize_url.clone(),
        public_url: config.web.public().to_owned(),
        guild_id: config.discord.guild_id.to_string(),
        capability: capability(config),
        session_secs: i64::try_from(config.web.session_hours.saturating_mul(3600))
            .unwrap_or(i64::MAX),
    }))
}

/// What the admin routes need: the store, the agent they change, and who may call them.
pub(super) fn admin_state(
    config: &Config,
    agent: Agent,
    store: Option<Arc<dyn crate::core::traits::admin::AdminStore>>,
    queries: Option<Arc<dyn crate::core::traits::knowledge::query::SourceQueries>>,
    web: Option<WebAuth>,
) -> AdminState {
    AdminState {
        store,
        agent,
        tenant: config.discord.guild_id.to_string(),
        service_token: config.engine.service_token.clone(),
        web,
        capability: capability(config),
        limits: AdminLimits {
            max_turns: config.agent.max_turns,
            model_slots: config.agent.model_slots,
            rate_limit_per_min: config.http.rate_limit_per_min,
            memory_max_per_user: config.memory.max_per_user,
            conversation_idle_days: config.store.conversation_idle_days,
        },
        max_instructions_chars: config.admin.max_instructions_chars,
        history_limit: config.admin.history_limit,
        traces: config
            .trace
            .enabled
            .then(|| Arc::new(JsonlTraces::new(&config.trace.dir)) as Arc<dyn TraceReader>),
        traces_limit: config.admin.traces_limit,
        queries,
        guardrails: guardrails(config),
        phoenix_ui_url: config
            .telemetry
            .phoenix_ui_url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
            .map(str::to_owned),
    }
}

/// The guardrail and policy settings as GET /admin/guardrails shows them.
fn guardrails(config: &Config) -> AdminGuardrails {
    let guardrail = &config.guardrail;
    AdminGuardrails {
        enabled: guardrail.enabled,
        denied_phrases: guardrail.denied_phrases.clone(),
        protected_terms: guardrail.protected_terms.clone(),
        redaction: guardrail.redaction.clone(),
        max_answer_chars: guardrail.max_answer_chars,
        replacement: guardrail.replacement.clone(),
        write_roles: config.policy.write_roles.clone(),
        allow_authenticated_reads: config.policy.allow_authenticated_reads,
        confirm_from: serde_json::to_value(config.policy.confirm_from)
            .ok()
            .and_then(|value| value.as_str().map(str::to_owned))
            .unwrap_or_default(),
    }
}

/// The role a session needs for the write side: the first write role.
fn capability(config: &Config) -> String {
    config
        .policy
        .write_roles
        .first()
        .cloned()
        .unwrap_or_else(|| "MANAGE_GUILD".to_owned())
}

/// What the memory routes need: the store, the clock offset, and the chat rate limit.
pub(super) fn memory_state(
    config: &Config,
    store: Arc<dyn MemoryStore>,
    rate_limit: RateLimiter,
    web: Option<WebAuth>,
) -> MemoryState {
    MemoryState {
        store,
        request_budget: Duration::from_secs(config.memory.request_timeout_secs),
        utc_offset_hours: config.prompt.utc_offset_hours,
        rate_limit,
        default_tenant: config.discord.guild_id.to_string(),
        service_token: config.engine.service_token.clone(),
        web,
    }
}

/// What the sandbox routes read and drive.
pub(super) fn sandbox_state(
    config: &Config,
    sandbox: Option<Arc<dyn Sandbox>>,
) -> crate::routes::sandbox::SandboxState {
    crate::routes::sandbox::SandboxState {
        sandbox,
        service_token: config.engine.service_token.clone(),
    }
}

/// The state the Canvas feed link routes read: the link store when Canvas is on.
pub(super) fn canvas_state(
    config: &Config,
    feeds: Option<Arc<dyn CanvasFeeds>>,
    web: Option<WebAuth>,
) -> CanvasState {
    CanvasState {
        feeds: feeds.filter(|_| config.canvas.enabled),
        hosts: config.canvas.hosts.clone(),
        service_token: config.engine.service_token.clone(),
        web,
    }
}

/// The state the reminder and notification routes read: the store when reminders are on.
pub(super) fn notification_state(
    config: &Config,
    store: Option<Arc<dyn ReminderStore>>,
    nudges: Option<Arc<dyn NudgeStore>>,
    web: Option<WebAuth>,
) -> NotificationState {
    NotificationState {
        store: store.filter(|_| config.reminders.enabled),
        nudges: nudges.filter(|_| config.nudges.enabled),
        nudge_defaults: background::defaults(config),
        default_tenant: config.discord.guild_id.to_string(),
        list_limit: config.reminders.list_limit,
        service_token: config.engine.service_token.clone(),
        web,
    }
}

/// The whole HTTP surface, with the state each group of routes reads.
pub(super) fn http_router(
    config: &Config,
    agent: Agent,
    stores: Stores,
    sandbox: Option<Arc<dyn Sandbox>>,
    home: HomeRules,
) -> anyhow::Result<axum::Router> {
    let web = web_auth(config)?;
    let admin = admin_state(
        config,
        agent.clone(),
        stores.admin,
        Some(Arc::clone(&stores.queries)),
        web.clone(),
    );
    let state = chat_state(
        config,
        agent,
        stores.conversations,
        stores.confirmations,
        web.clone(),
        home,
        stores.canvas.clone(),
    );
    let memories = memory_state(
        config,
        Arc::clone(&stores.memory),
        state.rate_limit.clone(),
        web.clone(),
    );
    let health = HealthState {
        probes: stores.probes,
        model_base_url: config.model.base_url.clone(),
        model_api_key: config.model.api_key.clone(),
    };
    let limits = Limits {
        max_body_bytes: config.http.max_body_bytes,
        concurrency: config.http.concurrency_limit,
    };
    let states = crate::routes::States {
        chat: state,
        health,
        memories,
        sandbox: sandbox_state(config, sandbox),
        canvas: canvas_state(config, stores.canvas, web.clone()),
        notifications: notification_state(config, stores.reminders, stores.nudges, web.clone()),
        web: web_state(config, web)?,
        admin,
    };
    Ok(crate::routes::router(
        states,
        limits,
        &config.http.cors_origins,
    ))
}
