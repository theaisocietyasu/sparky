//! Recorded requests: the newest ones, and every event of one of them.

use std::io;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use tokio::task::spawn_blocking;
use uuid::Uuid;

use super::AdminState;
use crate::core::traits::trace::TraceReader;
use crate::routes::failure::{Handled, refuse};

/// GET /admin/traces: the newest requests with who asked, what, and how each ended.
pub(super) async fn list(State(state): State<AdminState>, headers: HeaderMap) -> Handled {
    state.require_moderator(&headers)?;
    let reader = require_reader(&state)?;
    let (tenant, limit) = (state.tenant, state.traces_limit);
    let read = move || reader.list(&tenant, limit);
    let mut traces = read_files(read, "the traces could not be read").await?;
    if let Some(base) = &state.phoenix_ui_url {
        for trace in &mut traces {
            trace.phoenix_url = trace.trace_id.as_deref().map(|id| phoenix_link(base, id));
        }
    }
    Ok(Json(traces).into_response())
}

/// GET /admin/traces/{id}: every recorded event of one request.
pub(super) async fn read(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Handled {
    let actor = state.require_moderator(&headers)?;
    let request_id = Uuid::parse_str(&id).map_err(|_| not_found())?;
    let reader = require_reader(&state)?;
    let tenant = state.tenant;
    let read = move || reader.read(&tenant, request_id);
    let events = read_files(read, "the trace could not be read")
        .await?
        .ok_or_else(not_found)?;
    tracing::info!(%request_id, %actor, "trace read by a moderator");
    Ok(Json(events).into_response())
}

/// The trace reader, or the 501 when trace recording is off.
fn require_reader(state: &AdminState) -> Result<Arc<dyn TraceReader>, Response> {
    state
        .traces
        .clone()
        .ok_or_else(|| refuse(StatusCode::NOT_IMPLEMENTED, "trace recording is off"))
}

// reading files blocks the thread its on. on an async thread that would freeze every other
// request too, so it goes to the threads tokio keeps for exactly this.
/// Runs read on a blocking thread. A failure is logged and answered with reason.
async fn read_files<T: Send + 'static>(
    read: impl FnOnce() -> io::Result<T> + Send + 'static,
    reason: &str,
) -> Result<T, Response> {
    match spawn_blocking(read).await {
        Ok(Ok(found)) => Ok(found),
        Ok(Err(error)) => {
            tracing::error!(%error, "{reason}");
            Err(refuse(StatusCode::SERVICE_UNAVAILABLE, reason))
        }
        Err(error) => {
            tracing::error!(%error, "{reason}: the task failed");
            Err(refuse(StatusCode::INTERNAL_SERVER_ERROR, reason))
        }
    }
}

/// The answer about a trace that is not there.
fn not_found() -> Response {
    refuse(StatusCode::NOT_FOUND, "no trace by that id")
}

/// The Phoenix page of trace_id under base.
fn phoenix_link(base: &str, trace_id: &str) -> String {
    format!("{}/redirects/traces/{trace_id}", base.trim_end_matches('/'))
}
