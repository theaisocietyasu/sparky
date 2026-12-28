//! GET /sandbox, DELETE /sandbox/{name}, POST /sandbox/enabled: what the agent runs and how to stop it.

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};

use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::types::http::sandbox::{Killed, Switch};
use crate::core::types::tools::sandbox::{SandboxError, SandboxReport};
use crate::routes::failure::{Handled, refuse};
use crate::routes::gate::Gate;

/// What the sandbox routes need. Every one of them takes the service token only.
#[derive(Clone)]
pub struct SandboxState {
    /// Tells who is calling.
    pub gate: Gate,
    /// The sandbox, absent when the engine runs without one.
    pub sandbox: Option<Arc<dyn Sandbox>>,
}

impl SandboxState {
    /// The sandbox, or the 501 that says there is none.
    fn require_sandbox(&self) -> Result<&dyn Sandbox, Response> {
        self.sandbox
            .as_deref()
            .ok_or_else(|| refuse(StatusCode::NOT_IMPLEMENTED, "this engine runs no sandbox"))
    }
}

/// The sandbox routes.
pub fn routes(state: SandboxState) -> Router {
    Router::new()
        .route("/sandbox", get(report))
        .route("/sandbox/enabled", post(switch))
        .route("/sandbox/{name}", delete(kill))
        .with_state(state)
}

/// The sessions running now and the commands the agent ran.
async fn report(State(state): State<SandboxState>, headers: HeaderMap) -> Handled {
    state.gate.require_service(&headers)?;
    let report = match &state.sandbox {
        Some(sandbox) => SandboxReport {
            enabled: sandbox.enabled(),
            sessions: sandbox.sessions(),
            commands: sandbox.commands(),
        },
        None => SandboxReport {
            enabled: false,
            sessions: Vec::new(),
            commands: Vec::new(),
        },
    };
    Ok(Json(report).into_response())
}

/// Removes one session container. Its workspace goes with it.
async fn kill(
    State(state): State<SandboxState>,
    headers: HeaderMap,
    Path(name): Path<String>,
) -> Handled {
    state.gate.require_service(&headers)?;
    match state.require_sandbox()?.kill(&name).await {
        Ok(()) => {
            tracing::info!(container = %name, "sandbox session killed by an operator");
            Ok(Json(Killed { name }).into_response())
        }
        Err(SandboxError::Refused(reason)) => Err(refuse(StatusCode::NOT_FOUND, reason)),
        Err(error) => {
            tracing::error!(%error, container = %name, "sandbox session was not killed");
            Err(refuse(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()))
        }
    }
}

/// Offers the tool to the agent, or stops offering it. Containers already up are left alone.
async fn switch(State(state): State<SandboxState>, headers: HeaderMap, body: Bytes) -> Handled {
    state.gate.require_service(&headers)?;
    let request: Switch = serde_json::from_slice(&body)
        .map_err(|error| refuse(StatusCode::BAD_REQUEST, error.to_string()))?;
    let enabled = request.enabled;
    state.require_sandbox()?.set_enabled(enabled);
    tracing::info!(enabled, "sandbox switched by an operator");
    Ok(Json(Switch { enabled }).into_response())
}
