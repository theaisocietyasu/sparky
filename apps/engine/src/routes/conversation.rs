//! POST /conversation/reset ends the open conversations of one caller in one channel. The web
//! session finds its home conversation, and lists, reads and deletes its own web conversations.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::json;
use uuid::Uuid;

use crate::core::traits::conversation::ConversationStore;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::Role;
use crate::core::types::conversation::{
    Home, ResetRequest, ResetResponse, StoredMessage, Turn, Visibility, WEB_CHANNEL, home_id,
};
use crate::core::types::store::StoreError;
use crate::routes::chat::ChatState;
use crate::routes::failure::{Failure, Handled, refuse};
use crate::routes::gate::Caller;
use crate::routes::home::welcome;

/// The conversation routes.
pub fn routes(state: ChatState) -> Router {
    Router::new()
        .route("/conversation/reset", post(reset))
        .route("/web/home", get(home))
        .route("/web/conversations", get(list))
        .route("/web/conversations/{id}", get(read).delete(delete))
        .with_state(state)
}

/// Ends every open conversation of the caller in the channel, any visibility. Next turn starts new.
pub async fn reset(
    State(state): State<ChatState>,
    headers: HeaderMap,
    Json(mut request): Json<ResetRequest>,
) -> Handled {
    if let Caller::Web(session) = state.gate.caller(&headers)? {
        request.user = session.user_id;
        request.tenant = None;
        WEB_CHANNEL.clone_into(&mut request.channel);
    }
    state.rate_limit.ensure_allowed(&request.user)?;
    if request.user.trim().is_empty() {
        return Err(refuse(StatusCode::BAD_REQUEST, "user_id is empty"));
    }
    if request.channel.trim().is_empty() {
        return Err(refuse(StatusCode::BAD_REQUEST, "channel_id is empty"));
    }
    let store = state.require_conversations()?;
    let tenant = state.tenant(request.tenant);
    let ctx = RequestContext::new(tenant, request.user, state.request_budget);
    let ended = store
        .end(&ctx, &request.channel)
        .await
        .map_err(|error| unavailable(&ctx, &error))?;
    tracing::info!(user = %ctx.user_id, ended, "conversations reset");
    Ok(Json(ResetResponse { ended }).into_response())
}

/// GET /web/conversations: the signed-in student's open web conversations, newest first.
pub async fn list(State(state): State<ChatState>, headers: HeaderMap) -> Handled {
    let (ctx, store) = web_caller(&state, &headers)?;
    let mut listed = store
        .list(&ctx, WEB_CHANNEL, state.web_lists.conversations)
        .await
        .map_err(|error| unavailable(&ctx, &error))?;
    for conversation in &mut listed {
        conversation.title = short_title(&conversation.title, state.web_lists.title_chars);
    }
    Ok(Json(listed).into_response())
}

/// GET /web/home: the id of the student's home conversation, made when missing.
pub async fn home(State(state): State<ChatState>, headers: HeaderMap) -> Handled {
    let (ctx, store) = web_caller(&state, &headers)?;
    let id = home_id(&ctx.tenant_id, &ctx.user_id);
    let ctx = ctx.with_conversation(id);
    store
        .ensure(&ctx, WEB_CHANNEL)
        .await
        .map_err(|error| unavailable(&ctx, &error))?;
    // The welcome is written once; a failure leaves home empty and is tried again next time.
    if let Err(error) = welcome(store.as_ref(), &ctx, &state.home.welcome).await {
        tracing::warn!(%error, "could not write the home welcome");
    }
    Ok(Json(Home { id }).into_response())
}

/// GET /web/conversations/{id}: the questions and answers of one of the student's conversations.
pub async fn read(
    State(state): State<ChatState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Handled {
    let (ctx, store) = web_caller(&state, &headers)?;
    let ctx = ctx.with_conversation(parse_id(&id)?);
    let is_theirs = store
        .owns(&ctx)
        .await
        .map_err(|error| unavailable(&ctx, &error))?;
    // 404 also when it exists but belongs to somebody else. a 403 would tell you that you guessed
    // a real id.
    if !is_theirs {
        return Err(not_found());
    }
    let stored = store
        .load(&ctx, state.web_lists.turns)
        .await
        .map_err(|error| unavailable(&ctx, &error))?;
    let turns: Vec<Turn> = stored.iter().filter_map(shown_turn).collect();
    Ok(Json(turns).into_response())
}

/// DELETE /web/conversations/{id}: deletes one of the student's conversations and its messages.
pub async fn delete(
    State(state): State<ChatState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Handled {
    let (ctx, store) = web_caller(&state, &headers)?;
    let ctx = ctx.with_conversation(parse_id(&id)?);
    let deleted = store
        .delete(&ctx)
        .await
        .map_err(|error| unavailable(&ctx, &error))?;
    if !deleted {
        return Err(not_found());
    }
    Ok(Json(json!({ "deleted": true })).into_response())
}

/// The context and the store of a signed-in student, or the refusal.
fn web_caller(
    state: &ChatState,
    headers: &HeaderMap,
) -> Result<(RequestContext, Arc<dyn ConversationStore>), Response> {
    let session = state.gate.require_session(headers)?;
    state.rate_limit.ensure_allowed(&session.user_id)?;
    let store = state.require_conversations()?;
    let ctx = RequestContext::new(state.tenant(None), session.user_id, state.request_budget)
        .with_visibility(Visibility::Private);
    Ok((ctx, store))
}

/// The conversation id in a path. One that is not an id is a conversation that does not exist.
fn parse_id(id: &str) -> Result<Uuid, Response> {
    Uuid::parse_str(id).map_err(|_| not_found())
}

/// A title on one line, cut to max_chars.
fn short_title(title: &str, max_chars: usize) -> String {
    let words: Vec<&str> = title.split_whitespace().collect();
    words.join(" ").chars().take(max_chars).collect()
}

/// A stored message as the page shows it. Tool traffic and empty messages are not shown.
fn shown_turn(stored: &StoredMessage) -> Option<Turn> {
    let role = match stored.message.role {
        Role::User => "user",
        Role::Assistant => "assistant",
        _ => return None,
    };
    let text = stored.message.content.trim();
    if text.is_empty() {
        return None;
    }
    Some(Turn {
        position: stored.position,
        role: role.to_owned(),
        text: text.to_owned(),
        notice: stored.message.notice.clone(),
    })
}

/// The answer about a conversation that is not there, or not theirs.
fn not_found() -> Response {
    refuse(StatusCode::NOT_FOUND, "no conversation by that id")
}

/// The answer when the store failed, logged. The caller is told only that.
fn unavailable(ctx: &RequestContext, error: &StoreError) -> Response {
    tracing::error!(%error, "conversation store failed");
    Failure::unavailable(ctx.request_id, "conversation store unavailable").into_response()
}
