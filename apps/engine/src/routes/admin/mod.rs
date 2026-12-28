//! /admin/*: moderators switch tools, edit the instructions with history and rollback, and deny held actions.

// changing sparky while its running: switch a tool off, edit the instructions, undo. no deploy,
// no restart. every change goes into the db first and then into the running agent, and at boot we
// play them back.
//
// changes    what a moderator changes, plus the history and the undo
// approvals  actions waiting on a students yes
// overview   read only: limits, guardrails, live sources
// traces     read only: what happened in one request

mod approvals;
mod changes;
mod overview;
mod traces;

use std::sync::Arc;

use axum::Router;
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use axum::routing::{get, post};

use crate::core::traits::admin::AdminStore;
use crate::core::traits::knowledge::query::SourceQueries;
use crate::core::traits::trace::TraceReader;
use crate::core::types::admin::{AdminGuardrails, AdminLimits};
use crate::core::types::store::StoreError;
use crate::routes::failure::refuse;
use crate::routes::gate::{Caller, Gate};
use crate::runtime::harness::agent::Agent;

pub use changes::restore;

/// What the admin routes need.
#[derive(Clone)]
pub struct AdminState {
    /// Tells who is calling.
    pub gate: Gate,
    /// The role a session needs.
    pub capability: String,
    /// Where changes are recorded. None when the engine keeps no local store.
    pub store: Option<Arc<dyn AdminStore>>,
    /// The agent whose tools and instructions change.
    pub agent: Agent,
    /// Scope the changes are recorded under.
    pub tenant: String,
    /// The settings that bound load.
    pub limits: AdminLimits,
    /// The guardrail and policy settings.
    pub guardrails: AdminGuardrails,
    /// The longest instructions accepted.
    pub max_instructions_chars: usize,
    /// Changes the history returns.
    pub history_limit: usize,
    /// Reads recorded traces. None when trace recording is off.
    pub traces: Option<Arc<dyn TraceReader>>,
    /// Traces the list returns.
    pub traces_limit: usize,
    /// Phoenix web address a trace links to. None leaves traces unlinked.
    pub phoenix_ui_url: Option<String>,
    /// The live query registry.
    pub queries: Option<Arc<dyn SourceQueries>>,
}

impl AdminState {
    /// Who is acting, or the response that refuses the call.
    fn require_moderator(&self, headers: &HeaderMap) -> Result<String, Response> {
        match self.gate.caller(headers)? {
            Caller::Service => Ok("service".to_owned()),
            Caller::Web(session) if session.roles.contains(&self.capability) => Ok(session.user_id),
            Caller::Web(session) => {
                tracing::warn!(user = %session.user_id, "admin route refused to a session without the write role");
                Err(refuse(
                    StatusCode::FORBIDDEN,
                    "this needs the server manager role",
                ))
            }
        }
    }

    /// The store, or the 501 that says there is none.
    fn require_store(&self) -> Result<&dyn AdminStore, Response> {
        self.store.as_deref().ok_or_else(|| {
            refuse(
                StatusCode::NOT_IMPLEMENTED,
                "this engine keeps no admin store",
            )
        })
    }
}

/// The admin routes.
pub fn routes(state: AdminState) -> Router {
    Router::new()
        .route("/admin/tools", get(changes::tools))
        .route("/admin/tools/{name}", post(changes::switch_tool))
        .route(
            "/admin/instructions",
            get(changes::instructions).put(changes::set_instructions),
        )
        .route("/admin/history", get(changes::history))
        .route("/admin/rollback/{id}", post(changes::rollback))
        .route("/admin/approvals", get(approvals::list))
        .route("/admin/approvals/{token}/deny", post(approvals::deny))
        .route("/admin/limits", get(overview::limits))
        .route("/admin/guardrails", get(overview::guardrails))
        .route("/admin/sources", get(overview::sources))
        .route("/admin/traces", get(traces::list))
        .route("/admin/traces/{id}", get(traces::read))
        .with_state(state)
}

/// The 503 for an admin store that failed, logged.
fn store_failed(error: &StoreError) -> Response {
    tracing::error!(%error, "admin store failed");
    refuse(
        StatusCode::SERVICE_UNAVAILABLE,
        "the admin store is unavailable",
    )
}
