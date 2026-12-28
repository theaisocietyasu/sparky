//! One turn: wait for a slot, find the conversation, run the agent, shape the answer.

use std::sync::Arc;

use axum::http::StatusCode;
use tokio::sync::OwnedSemaphorePermit;
use tokio::sync::mpsc::UnboundedSender;
use tokio::time::timeout;
use uuid::Uuid;

use super::place::{self, Place};
use super::state::{AttachmentRules, ChatState};
use crate::core::types::agent::Answer;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::WEB_CHANNEL;
use crate::core::types::conversation::file::FileAttachment;
use crate::core::types::conversation::image::Attachment;
use crate::core::types::http::chat::{ChatRequest, ChatResponse};
use crate::core::types::trace::progress::Progress;
use crate::routes::failure::Failure;

/// Runs one turn, reporting its steps to watcher when the caller wants them.
pub(super) async fn run_turn(
    state: &ChatState,
    request: ChatRequest,
    watcher: Option<UnboundedSender<Progress>>,
) -> Result<ChatResponse, Failure> {
    let message = question(&state.attachments, &request)?;
    // the http layer cant count these for us: for a stream it thinks the request is over once the
    // headers are out.
    // Held for the whole turn, detached streaming turns included, so together they stay bounded.
    let _slot = wait_for_slot(state).await?;

    let place = Place::from(&request);
    let can_open_topic = !has_attachments(&request) && place.channel_id == WEB_CHANNEL;
    let mut ctx = place::open(state, turn_context(state, request), &place).await?;
    if can_open_topic {
        ctx = place::thread_for_new_topic(state, ctx, &message).await;
    }
    if let Some(progress_sender) = watcher {
        ctx = ctx.listening_to(progress_sender);
    }
    match state.agent.run(&ctx, &message).await {
        Ok(answer) => Ok(chat_response(&ctx, answer)),
        Err(error) => Err(Failure::from_agent(ctx.request_id, error)),
    }
}

/// What the student asks. An empty message is a question only when something is attached.
fn question(rules: &AttachmentRules, request: &ChatRequest) -> Result<String, Failure> {
    if !request.message.trim().is_empty() {
        return Ok(request.message.clone());
    }
    if has_attachments(request) {
        return Ok(rules.question_without_text.clone());
    }
    Err(Failure::new(
        StatusCode::BAD_REQUEST,
        Uuid::nil(),
        "message is empty",
    ))
}

/// Whether the message carries an image or a file.
fn has_attachments(request: &ChatRequest) -> bool {
    !request.images.is_empty() || !request.files.is_empty()
}

/// One of the turn slots, or the refusal when none frees up in time.
async fn wait_for_slot(state: &ChatState) -> Result<OwnedSemaphorePermit, Failure> {
    let free = Arc::clone(&state.turns).acquire_owned();
    if let Ok(Ok(slot)) = timeout(state.turn_wait, free).await {
        return Ok(slot);
    }
    tracing::warn!("every turn slot is busy; the turn is refused");
    Err(Failure::unavailable(
        Uuid::nil(),
        "busy answering other questions; ask again in a minute",
    ))
}

/// Who asks, how much they may see, and what they attached.
fn turn_context(state: &ChatState, request: ChatRequest) -> RequestContext {
    let rules = &state.attachments;
    let images = Attachment::accepted(request.images, rules.max_images);
    let files = FileAttachment::accepted(request.files, rules.max_files, rules.max_file_bytes);
    let tenant = state.tenant(request.tenant_id);
    RequestContext::new(tenant, request.user_id, state.request_budget)
        .with_widgets(request.channel_id == WEB_CHANNEL)
        .with_roles(request.roles)
        .with_visibility(request.visibility)
        .replying_to(request.reply_to)
        .with_images(images)
        .with_files(files)
}

/// The response body for a finished run.
pub(super) fn chat_response(ctx: &RequestContext, answer: Answer) -> ChatResponse {
    ChatResponse {
        request_id: ctx.request_id,
        conversation_id: ctx.conversation_id,
        citations: answer.citations(),
        text: answer.text,
        confirmation: answer.confirmation,
        status: answer.status,
        steps: answer.steps,
        tools: answer.tool_runs,
        memories: answer.memories,
        tokens: answer.usage.total(),
        cost_usd: answer.cost_usd,
    }
}
