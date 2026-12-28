//! The HTTP surface: the state each group of routes reads, and the router over them.

// every group of routes gets its own small state with only what it needs. so the memory routes
// cant accidentally touch the sandbox.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use tokio::sync::Semaphore;

use super::background;
use super::store::Stores;
use crate::core::config::Config;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::traits::trace::TraceReader;
use crate::core::types::admin::{AdminGuardrails, AdminLimits};
use crate::routes::admin::AdminState;
use crate::routes::canvas::CanvasState;
use crate::routes::chat::{AttachmentRules, ChatState, PastedFeeds, WebLists};
use crate::routes::gate::{Gate, RateLimiter, WebAuth};
use crate::routes::health::HealthState;
use crate::routes::home::HomeRules;
use crate::routes::memories::MemoryState;
use crate::routes::notifications::NotificationState;
use crate::routes::sandbox::SandboxState;
use crate::routes::web::WebState;
use crate::routes::{self, Limits, States};
use crate::runtime::harness::agent::Agent;
use crate::runtime::harness::trace::JsonlTraces;
use crate::stores::discord::DiscordOAuth;

/// The role that may change things when the policy names none.
const DEFAULT_CAPABILITY: &str = "MANAGE_GUILD";

/// The whole HTTP surface, with the state each group of routes reads.
pub(super) fn http_router(
    config: &Config,
    agent: &Agent,
    stores: &Stores,
    sandbox: Option<Arc<dyn Sandbox>>,
    home: HomeRules,
) -> anyhow::Result<Router> {
    let gate = Gate {
        service_token: config.engine.service_token.clone(),
        web: web_auth(config)?,
    };
    // One count per user over the chat and the memory routes together.
    let rate_limit = RateLimiter::new(config.http.rate_limit_per_min);
    let states = States {
        chat: chat_state(config, &gate, &rate_limit, agent, stores, home),
        health: health_state(config, stores),
        memories: memory_state(config, &gate, &rate_limit, stores),
        sandbox: SandboxState {
            gate: gate.clone(),
            sandbox,
        },
        canvas: canvas_state(config, &gate, stores),
        notifications: notification_state(config, &gate, stores),
        web: web_state(config, gate.web.as_ref())?,
        admin: admin_state(config, &gate, agent, stores),
    };
    let limits = Limits {
        max_body_bytes: config.http.max_body_bytes,
        concurrency: config.http.concurrency_limit,
    };
    Ok(routes::router(states, limits, &config.http.cors_origins))
}

/// The session reader, when the web sign-in is on.
fn web_auth(config: &Config) -> anyhow::Result<Option<WebAuth>> {
    if !config.web.enabled {
        return Ok(None);
    }
    let key = config.web.decode_key()?;
    let auth = WebAuth::new(&key, &config.web.cookie_name, config.web.site());
    Ok(Some(auth))
}

/// What the chat routes need, gathered from the settings that describe it.
fn chat_state(
    config: &Config,
    gate: &Gate,
    rate_limit: &RateLimiter,
    agent: &Agent,
    stores: &Stores,
    home: HomeRules,
) -> ChatState {
    ChatState {
        gate: gate.clone(),
        rate_limit: rate_limit.clone(),
        agent: agent.clone(),
        conversations: Some(Arc::clone(&stores.conversations)),
        confirmations: Some(Arc::clone(&stores.confirmations)),
        request_budget: Duration::from_secs(config.agent.request_timeout_secs),
        default_tenant: config.tenant(),
        turns: Arc::new(Semaphore::new(config.agent.max_turns.max(1))),
        turn_wait: Duration::from_secs(config.agent.turn_queue_wait_secs),
        attachments: AttachmentRules {
            max_images: config.agent.max_images,
            max_files: config.agent.max_files,
            max_file_bytes: config.agent.max_file_bytes,
            question_without_text: config.prompt.attachments_only_input.clone(),
        },
        web_lists: WebLists {
            conversations: config.web.conversation_list,
            turns: config.web.conversation_turns,
            title_chars: config.web.title_chars,
        },
        home,
        canvas: pasted_feeds(config, stores),
    }
}

/// Where a Canvas link pasted in chat goes, when Canvas is on.
fn pasted_feeds(config: &Config, stores: &Stores) -> Option<PastedFeeds> {
    Some(PastedFeeds {
        feeds: stores.canvas.clone()?,
        hosts: config.canvas.hosts.clone(),
        saved_line: config.canvas.saved_line.clone(),
        save_failed_line: config.canvas.save_failed_line.clone(),
    })
}

/// What readiness asks: every store, and the model endpoint.
fn health_state(config: &Config, stores: &Stores) -> HealthState {
    HealthState {
        probes: stores.probes.clone(),
        model_base_url: config.model.base_url.clone(),
        model_api_key: config.model.api_key.clone(),
    }
}

/// What the memory routes need: the store, the clock, and the chat rate limit.
fn memory_state(
    config: &Config,
    gate: &Gate,
    rate_limit: &RateLimiter,
    stores: &Stores,
) -> MemoryState {
    MemoryState {
        gate: gate.clone(),
        rate_limit: rate_limit.clone(),
        store: Arc::clone(&stores.memory),
        request_budget: Duration::from_secs(config.memory.request_timeout_secs),
        offset: config.prompt.offset(),
        default_tenant: config.tenant(),
    }
}

/// What the Canvas feed link routes read. The store is there only when Canvas is on.
fn canvas_state(config: &Config, gate: &Gate, stores: &Stores) -> CanvasState {
    CanvasState {
        gate: gate.clone(),
        feeds: stores.canvas.clone(),
        hosts: config.canvas.hosts.clone(),
    }
}

/// What the reminder and notification routes read. Each store is there only when it is on.
fn notification_state(config: &Config, gate: &Gate, stores: &Stores) -> NotificationState {
    NotificationState {
        gate: gate.clone(),
        reminders: stores.reminders.clone(),
        nudges: stores.nudges.clone(),
        nudge_defaults: background::nudge_defaults(config),
        default_tenant: config.tenant(),
        list_limit: config.reminders.list_limit,
    }
}

/// The sign-in routes and the Discord client behind them, when the web sign-in is on.
fn web_state(config: &Config, auth: Option<&WebAuth>) -> anyhow::Result<Option<WebState>> {
    let Some(auth) = auth else {
        return Ok(None);
    };
    let web = &config.web;
    let client_id = web.discord_client_id.clone().unwrap_or_default();
    let secret = web
        .discord_client_secret
        .clone()
        .ok_or_else(|| anyhow::anyhow!("SPARKY_WEB__DISCORD_CLIENT_SECRET is not set"))?;
    let timeout = Duration::from_secs(web.timeout_secs);
    let identity = DiscordOAuth::new(&web.discord_api, &client_id, secret, timeout)
        .map_err(|error| anyhow::anyhow!("web sign-in: {error}"))?;
    let session_secs = web.session_hours.saturating_mul(3600);
    tracing::info!(site = %web.site(), "web sign-in on");
    Ok(Some(WebState {
        identity: Arc::new(identity),
        auth: auth.clone(),
        client_id,
        authorize_url: web.discord_authorize_url.clone(),
        public_url: web.public().to_owned(),
        guild_id: config.tenant(),
        capability: capability(config),
        session_secs: i64::try_from(session_secs).unwrap_or(i64::MAX),
    }))
}

/// What the admin routes need: the store, the agent they change, and who may call them.
fn admin_state(config: &Config, gate: &Gate, agent: &Agent, stores: &Stores) -> AdminState {
    AdminState {
        gate: gate.clone(),
        capability: capability(config),
        store: Some(Arc::clone(&stores.admin)),
        agent: agent.clone(),
        tenant: config.tenant(),
        limits: AdminLimits {
            max_turns: config.agent.max_turns,
            model_slots: config.agent.model_slots,
            rate_limit_per_min: config.http.rate_limit_per_min,
            memory_max_per_user: config.memory.max_per_user,
            conversation_idle_days: config.store.conversation_idle_days,
        },
        guardrails: guardrails(config),
        max_instructions_chars: config.admin.max_instructions_chars,
        history_limit: config.admin.history_limit,
        traces: trace_reader(config),
        traces_limit: config.admin.traces_limit,
        phoenix_ui_url: phoenix_ui_url(config),
        queries: Some(Arc::clone(&stores.queries)),
    }
}

/// The guardrail and policy settings as GET /admin/guardrails shows them.
fn guardrails(config: &Config) -> AdminGuardrails {
    let guardrail = &config.guardrail;
    let confirm_from = serde_json::to_value(config.policy.confirm_from).unwrap_or_default();
    AdminGuardrails {
        enabled: guardrail.enabled,
        denied_phrases: guardrail.denied_phrases.clone(),
        protected_terms: guardrail.protected_terms.clone(),
        redaction: guardrail.redaction.clone(),
        max_answer_chars: guardrail.max_answer_chars,
        replacement: guardrail.replacement.clone(),
        write_roles: config.policy.write_roles.clone(),
        allow_authenticated_reads: config.policy.allow_authenticated_reads,
        confirm_from: confirm_from.as_str().unwrap_or_default().to_owned(),
    }
}

/// The reader of recorded traces, when they are recorded.
fn trace_reader(config: &Config) -> Option<Arc<dyn TraceReader>> {
    if !config.trace.enabled {
        return None;
    }
    Some(Arc::new(JsonlTraces::new(&config.trace.dir)))
}

/// Where a browser opens Phoenix, when it is set.
fn phoenix_ui_url(config: &Config) -> Option<String> {
    let url = config.telemetry.phoenix_ui_url.as_deref()?.trim();
    (!url.is_empty()).then(|| url.to_owned())
}

/// The role a session needs for the write side: the first write role.
fn capability(config: &Config) -> String {
    let first = config.policy.write_roles.first().cloned();
    first.unwrap_or_else(|| DEFAULT_CAPABILITY.to_owned())
}
