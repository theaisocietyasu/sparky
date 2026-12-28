//! GET /sandbox, DELETE /sandbox/{name}, POST /sandbox/enabled: what the agent runs and how to stop it.

use std::sync::Arc;

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use secrecy::SecretString;

use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::types::http::sandbox::{Killed, Switch};
use crate::core::types::tools::sandbox::{SandboxError, SandboxReport};
use crate::routes::auth::authorized;

/// What the sandbox routes need.
#[derive(Clone)]
pub struct SandboxState {
    /// The sandbox, absent when the engine runs without one.
    pub sandbox: Option<Arc<dyn Sandbox>>,
    /// Bearer token every caller must present.
    pub service_token: SecretString,
}

/// The sessions running now and the commands the agent ran.
pub async fn report(State(state): State<SandboxState>, headers: HeaderMap) -> Response {
    if !authorized(&headers, &state.service_token) {
        return (StatusCode::UNAUTHORIZED, "missing or wrong bearer token").into_response();
    }
    let Some(sandbox) = &state.sandbox else {
        return Json(SandboxReport {
            enabled: false,
            sessions: Vec::new(),
            commands: Vec::new(),
        })
        .into_response();
    };
    Json(SandboxReport {
        enabled: sandbox.enabled(),
        sessions: sandbox.sessions(),
        commands: sandbox.commands(),
    })
    .into_response()
}

/// Removes one session container. Its workspace goes with it.
pub async fn kill(
    State(state): State<SandboxState>,
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Response {
    if !authorized(&headers, &state.service_token) {
        return (StatusCode::UNAUTHORIZED, "missing or wrong bearer token").into_response();
    }
    let Some(sandbox) = &state.sandbox else {
        return (StatusCode::NOT_IMPLEMENTED, "this engine runs no sandbox").into_response();
    };
    match sandbox.kill(&name).await {
        Ok(()) => {
            tracing::info!(container = %name, "sandbox session killed by an operator");
            Json(Killed { name }).into_response()
        }
        Err(SandboxError::Refused(reason)) => (StatusCode::NOT_FOUND, reason).into_response(),
        Err(error) => {
            tracing::error!(%error, container = %name, "sandbox session was not killed");
            (StatusCode::INTERNAL_SERVER_ERROR, error.to_string()).into_response()
        }
    }
}

/// Offers the tool to the agent, or stops offering it. Containers already up are left alone.
pub async fn switch(
    State(state): State<SandboxState>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    if !authorized(&headers, &state.service_token) {
        return (StatusCode::UNAUTHORIZED, "missing or wrong bearer token").into_response();
    }
    let request: Switch = match serde_json::from_slice(&body) {
        Ok(request) => request,
        Err(error) => return (StatusCode::BAD_REQUEST, error.to_string()).into_response(),
    };
    let Some(sandbox) = &state.sandbox else {
        return (StatusCode::NOT_IMPLEMENTED, "this engine runs no sandbox").into_response();
    };
    sandbox.set_enabled(request.enabled);
    tracing::info!(enabled = request.enabled, "sandbox switched by an operator");
    Json(Switch {
        enabled: request.enabled,
    })
    .into_response()
}
