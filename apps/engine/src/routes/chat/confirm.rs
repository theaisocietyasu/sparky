//! POST /confirm: the yes or no to an action the agent is holding.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;
use serde_json::json;

use super::place::ensure_owner;
use super::state::ChatState;
use super::turn::chat_response;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::Visibility;
use crate::core::types::http::chat::ConfirmRequest;
use crate::routes::failure::{Failure, Handled};
use crate::routes::gate::Caller;

/// Answers a held action: approve runs it, deny drops it. Token is single use, tied to the caller.
pub async fn confirm(
    State(state): State<ChatState>,
    headers: HeaderMap,
    Json(mut request): Json<ConfirmRequest>,
) -> Handled {
    if let Caller::Web(session) = state.gate.caller(&headers)? {
        request.user_id = session.user_id;
        request.tenant_id = None;
        request.visibility = Visibility::Private;
    }
    let store = state.require_confirmations()?;
    let tenant = state.tenant(request.tenant_id);
    let ctx = RequestContext::new(tenant, request.user_id, state.request_budget)
        .with_conversation(request.conversation_id)
        .with_visibility(request.visibility);
    ensure_owner(&state, &ctx).await?;

    let claimed = store
        .claim(&ctx, request.token, request.approve)
        .await
        .map_err(|error| {
            tracing::error!(%error, "confirmation store failed");
            Failure::unavailable(ctx.request_id, "a store is unavailable")
        })?;
    // Expired, already answered, or held for another caller.
    let pending = claimed.ok_or_else(|| {
        Failure::new(
            StatusCode::CONFLICT,
            ctx.request_id,
            "that approval is no longer open",
        )
    })?;
    if !request.approve {
        let denied = json!({
            "request_id": ctx.request_id,
            "conversation_id": ctx.conversation_id,
            "status": "denied",
            "text": "Fine, I will not do that.",
        });
        return Ok(Json(denied).into_response());
    }
    let answer = state
        .agent
        .resume(&ctx, pending)
        .await
        .map_err(|error| Failure::from_agent(ctx.request_id, error))?;
    Ok(Json(chat_response(&ctx, answer)).into_response())
}
