//! POST /chat: one message, one answer with citations. /chat/stream: same turn, step events too.

// the front door. this file is only "who are you and are you allowed to", the work is next door:
// turn      sets up one turn and hands it to the agent
// place     which conversation the turn lands in, and if its really theirs
// events    the live version of the same turn
// confirm   the yes or no to an action the agent asked about
// span      what we record about the turn
// state     what all of them read

mod confirm;
mod events;
mod place;
pub mod span;
mod state;
mod turn;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};
use tokio::sync::{mpsc, oneshot};
use tracing::Instrument;

use crate::core::types::conversation::{Visibility, WEB_CHANNEL};
use crate::core::types::http::chat::ChatRequest;
use crate::core::types::http::web::Session;
use crate::routes::failure::Handled;
use crate::routes::gate::Caller;

pub use confirm::confirm;

pub use state::{AttachmentRules, ChatState, PastedFeeds, WebLists};

use self::span::{adopt_parent, record_outcome, turn_span};
use self::turn::run_turn;

/// The chat routes.
pub fn routes(state: ChatState) -> Router {
    Router::new()
        .route("/chat", post(chat))
        .route("/chat/stream", post(stream))
        .route("/confirm", post(confirm))
        .with_state(state)
}

/// Handles one chat turn. Runs under an http.chat span parented to the traceparent of the caller.
pub async fn chat(
    State(state): State<ChatState>,
    headers: HeaderMap,
    Json(request): Json<ChatRequest>,
) -> Handled {
    let request = admit(&state, &headers, request).await?;
    let span = turn_span!("http.chat", request);
    adopt_parent(&span, &headers);
    let outcome = run_turn(&state, request, None)
        .instrument(span.clone())
        .await;
    record_outcome(&span, &outcome);
    Ok(Json(outcome?).into_response())
}

// the turn runs in its own task. so if you close the tab in the middle the turn still finishes
// and gets saved, and the answer is there when you come back.
/// The same turn as chat, reported live: progress events, then one answer event, then done.
pub async fn stream(
    State(state): State<ChatState>,
    headers: HeaderMap,
    Json(request): Json<ChatRequest>,
) -> Handled {
    let request = admit(&state, &headers, request).await?;
    let span = turn_span!("http.chat.stream", request);
    adopt_parent(&span, &headers);

    let (progress_sender, progress_receiver) = mpsc::unbounded_channel();
    let (answer_sender, answer_receiver) = oneshot::channel();
    let outcome_span = span.clone();
    let turn = async move {
        let outcome = run_turn(&state, request, Some(progress_sender)).await;
        record_outcome(&outcome_span, &outcome);
        // The receiver is gone only when the client has disconnected.
        let _ = answer_sender.send(outcome);
    };
    tokio::spawn(turn.instrument(span));

    Ok(events::live(progress_receiver, answer_receiver))
}

/// The request as it may run: from a known caller, under the limit, with no Canvas link left in it.
async fn admit(
    state: &ChatState,
    headers: &HeaderMap,
    mut request: ChatRequest,
) -> Result<ChatRequest, Response> {
    if let Caller::Web(session) = state.gate.caller(headers)? {
        run_as_student(&mut request, session);
    }
    state.rate_limit.ensure_allowed(&request.user_id)?;
    // Before the span records the message, so a pasted feed link is never traced.
    if let Some(pasted) = &state.canvas {
        pasted
            .take_from(&mut request.message, &request.user_id)
            .await;
    }
    Ok(request)
}

// the request says who it is from, but this one came from a browser, so we throw that away and
// take it from the session.
/// Rewrites a turn to run as the signed-in student in their private web chat.
fn run_as_student(request: &mut ChatRequest, session: Session) {
    request.user_id = session.user_id;
    request.roles = session.roles;
    request.tenant_id = None;
    request.visibility = Visibility::Private;
    WEB_CHANNEL.clone_into(&mut request.channel_id);
}
