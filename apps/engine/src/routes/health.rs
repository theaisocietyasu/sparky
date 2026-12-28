//! Liveness and readiness.

// two different questions. live: is the process running at all? ready: can it actually answer, so
// is the db there, and the model? if the model is down we are alive but not ready, and restarting
// the engine wouldnt help anyone.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use secrecy::{ExposeSecret, SecretString};

use crate::core::traits::health::Probe;
use crate::core::types::http::health::Readiness;

/// Longest readiness waits for the model endpoint.
const MODEL_TIMEOUT: Duration = Duration::from_secs(5);

/// What readiness checks.
#[derive(Clone)]
pub struct HealthState {
    /// The stores every request needs.
    pub probes: Vec<Arc<dyn Probe>>,
    /// Chat model base URL, ending in /v1.
    pub model_base_url: String,
    /// Bearer key the chat model endpoint takes.
    pub model_api_key: SecretString,
}

/// The health routes.
pub fn routes(state: HealthState) -> Router {
    Router::new()
        .route("/health/live", get(live))
        .route("/health/ready", get(ready))
        .with_state(state)
}

/// Process is up.
async fn live() -> StatusCode {
    StatusCode::OK
}

/// Returns 200 when every store probe and the model endpoint answer, 503 with the report otherwise.
pub async fn ready(State(state): State<HealthState>) -> Response {
    let mut stores = BTreeMap::new();
    for probe in &state.probes {
        let up = probe.ready().await;
        if !up {
            tracing::warn!(store = probe.name(), "readiness: store did not answer");
        }
        stores.insert(probe.name(), up);
    }
    let model = is_model_ready(&state).await;
    let is_ready = model && stores.values().all(|up| *up);
    let report = Readiness { stores, model };
    let status = if is_ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(report)).into_response()
}

/// Whether the model endpoint answers a request for its models.
async fn is_model_ready(state: &HealthState) -> bool {
    let url = format!("{}/models", state.model_base_url.trim_end_matches('/'));
    let sent = reqwest::Client::new()
        .get(url)
        .bearer_auth(state.model_api_key.expose_secret())
        .timeout(MODEL_TIMEOUT)
        .send()
        .await;
    match sent {
        Ok(response) if response.status().is_success() => true,
        Ok(response) => {
            tracing::warn!(status = %response.status(), "readiness: model endpoint refused");
            false
        }
        Err(error) => {
            tracing::warn!(%error, "readiness: model endpoint did not answer");
            false
        }
    }
}
