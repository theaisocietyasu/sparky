//! The settings a moderator can read and not change: limits, guardrails, and the live sources.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use serde_json::json;

use super::AdminState;
use crate::routes::failure::{Handled, refuse};

/// GET /admin/limits: the settings that bound load, read only.
pub(super) async fn limits(State(state): State<AdminState>, headers: HeaderMap) -> Handled {
    state.require_moderator(&headers)?;
    Ok(Json(state.limits).into_response())
}

/// GET /admin/guardrails: what the guardrail refuses or hides, and what the policy allows.
pub(super) async fn guardrails(State(state): State<AdminState>, headers: HeaderMap) -> Handled {
    state.require_moderator(&headers)?;
    Ok(Json(state.guardrails).into_response())
}

/// GET /admin/sources: the live query sources Platform publishes.
pub(super) async fn sources(State(state): State<AdminState>, headers: HeaderMap) -> Handled {
    state.require_moderator(&headers)?;
    let Some(queries) = &state.queries else {
        return Ok(Json(json!([])).into_response());
    };
    let sources = queries.sources().await.map_err(|error| {
        tracing::error!(%error, "live sources not listed");
        refuse(StatusCode::BAD_GATEWAY, "Platform did not list its sources")
    })?;
    Ok(Json(sources).into_response())
}
