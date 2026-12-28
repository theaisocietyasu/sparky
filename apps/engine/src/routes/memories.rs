//! POST /memories/list shows what Sparky remembers about one user. POST /memories/forget removes it.

use std::fmt;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use chrono::{DateTime, FixedOffset, Utc};

use crate::core::traits::memory::MemoryStore;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::memory::listing::{
    ListedMemory, MemoryForgetRequest, MemoryForgetResponse, MemoryList, MemoryListRequest,
};
use crate::core::types::memory::{Memory, MemoryKind};
use crate::routes::failure::{Handled, refuse};
use crate::routes::gate::{Caller, Gate, RateLimiter};

/// What the memory routes need.
#[derive(Clone)]
pub struct MemoryState {
    /// Tells who is calling.
    pub gate: Gate,
    /// Per-user request limit, shared with the chat routes.
    pub rate_limit: RateLimiter,
    /// Where the memories are.
    pub store: Arc<dyn MemoryStore>,
    /// Wall-clock budget for one call.
    pub request_budget: Duration,
    /// The clock the dates are written in.
    pub offset: FixedOffset,
    /// Tenant used when the client sends none.
    pub default_tenant: String,
}

impl MemoryState {
    /// The context of the caller, or the response that refuses the call.
    fn require_caller(
        &self,
        headers: &HeaderMap,
        user_id: String,
        tenant_id: Option<String>,
    ) -> Result<RequestContext, Response> {
        let (user_id, tenant_id) = match self.gate.caller(headers)? {
            Caller::Service => (user_id, tenant_id),
            Caller::Web(session) => (session.user_id, None),
        };
        self.rate_limit.ensure_allowed(&user_id)?;
        if user_id.trim().is_empty() {
            return Err(refuse(StatusCode::BAD_REQUEST, "user_id is empty"));
        }
        let tenant = tenant_id.unwrap_or_else(|| self.default_tenant.clone());
        Ok(RequestContext::new(tenant, user_id, self.request_budget))
    }

    /// One memory as the list shows it.
    fn listed(&self, number: usize, memory: &Memory) -> ListedMemory {
        let due = match memory.kind {
            MemoryKind::Task => memory.expires_at.map(|time| self.day(time)),
            _ => None,
        };
        ListedMemory {
            number,
            id: memory.short_id(),
            kind: memory.kind.as_str().to_owned(),
            text: memory.content.clone(),
            created_at: self.day(memory.created_at),
            due,
        }
    }

    /// The local day of a moment, YYYY-MM-DD.
    fn day(&self, time: DateTime<Utc>) -> String {
        let local = time.with_timezone(&self.offset);
        local.format("%Y-%m-%d").to_string()
    }
}

/// The memory routes.
pub fn routes(state: MemoryState) -> Router {
    Router::new()
        .route("/memories/list", post(list))
        .route("/memories/forget", post(forget))
        .with_state(state)
}

/// Lists the caller's memories, numbered from 1 in recall order.
async fn list(
    State(state): State<MemoryState>,
    headers: HeaderMap,
    Json(request): Json<MemoryListRequest>,
) -> Handled {
    let ctx = state.require_caller(&headers, request.user_id, request.tenant_id)?;
    let held = state
        .store
        .recall(&ctx)
        .await
        .map_err(|error| store_failed(&error, "list"))?;
    let mut memories = Vec::with_capacity(held.len());
    for (index, memory) in held.iter().enumerate() {
        memories.push(state.listed(index + 1, memory));
    }
    Ok(Json(MemoryList { memories }).into_response())
}

/// Removes one memory by its number in the list, or every memory when no number is sent.
async fn forget(
    State(state): State<MemoryState>,
    headers: HeaderMap,
    Json(request): Json<MemoryForgetRequest>,
) -> Handled {
    let ctx = state.require_caller(&headers, request.user_id, request.tenant_id)?;
    let removed = match request.number {
        Some(number) => forget_one(&state, &ctx, number).await?,
        None => state
            .store
            .forget_all(&ctx)
            .await
            .map_err(|error| store_failed(&error, "forget"))?,
    };
    tracing::info!(user = %ctx.user_id, removed, "memories forgotten");
    Ok(Json(MemoryForgetResponse { removed }).into_response())
}

/// Removes the memory with this number in the list. Returns how many went, 0 or 1.
async fn forget_one(
    state: &MemoryState,
    ctx: &RequestContext,
    number: usize,
) -> Result<u64, Response> {
    let held = state
        .store
        .recall(ctx)
        .await
        .map_err(|error| store_failed(&error, "forget"))?;
    let memory = number
        .checked_sub(1)
        .and_then(|index| held.get(index))
        .ok_or_else(|| refuse(StatusCode::NOT_FOUND, "no memory with that number"))?;
    let was_there = state
        .store
        .forget(ctx, memory.id)
        .await
        .map_err(|error| store_failed(&error, "forget"))?;
    Ok(u64::from(was_there))
}

/// The 503 for a memory store that failed, logged with the action it failed at.
fn store_failed(error: &impl fmt::Display, action: &str) -> Response {
    tracing::error!(%error, "memory {action} failed");
    refuse(
        StatusCode::SERVICE_UNAVAILABLE,
        "could not reach the memory store",
    )
}
