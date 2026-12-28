//! Actions waiting on a student: what is held, and denying one.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use serde_json::json;

use super::{AdminState, store_failed};
use crate::routes::failure::{Handled, refuse};

/// GET /admin/approvals: actions waiting on a student, without their arguments.
pub(super) async fn list(State(state): State<AdminState>, headers: HeaderMap) -> Handled {
    state.require_moderator(&headers)?;
    let held = state
        .require_store()?
        .held(&state.tenant)
        .await
        .map_err(|error| store_failed(&error))?;
    Ok(Json(held).into_response())
}

/// POST /admin/approvals/{token}/deny: denies a held action so it can no longer run.
pub(super) async fn deny(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> Handled {
    let actor = state.require_moderator(&headers)?;
    let was_waiting = state
        .require_store()?
        .deny(&state.tenant, &token)
        .await
        .map_err(|error| store_failed(&error))?;
    if !was_waiting {
        return Err(refuse(StatusCode::NOT_FOUND, "that action is not waiting"));
    }
    tracing::info!(%token, %actor, "held action denied by a moderator");
    Ok(Json(json!({ "denied": true })).into_response())
}
