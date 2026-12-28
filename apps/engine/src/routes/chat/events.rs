//! The live view of a turn as server-sent events.

// sse = one normal http response that we just never close, and we keep writing events into it.

use std::convert::Infallible;

use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use futures::{StreamExt, stream};
use serde::Serialize;
use serde_json::json;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot;
use tokio_stream::wrappers::UnboundedReceiverStream;

use crate::core::types::http::chat::ChatResponse;
use crate::core::types::trace::progress::Progress;
use crate::routes::failure::Failure;

/// The stream of a turn: a progress event per step, one answer or error event, then done.
pub(super) fn live(
    progress: UnboundedReceiver<Progress>,
    answer: oneshot::Receiver<Result<ChatResponse, Failure>>,
) -> Response {
    let steps = UnboundedReceiverStream::new(progress).map(|step| event("progress", &step));
    let last = stream::once(async move { last_event(answer.await) });
    let done = stream::once(async { event("done", &json!({})) });
    let events = steps.chain(last).chain(done);
    Sse::new(events.map(Ok::<Event, Infallible>)).into_response()
}

/// The event that says how the turn ended.
fn last_event(ended: Result<Result<ChatResponse, Failure>, oneshot::error::RecvError>) -> Event {
    match ended {
        Ok(Ok(answer)) => event("answer", &answer),
        Ok(Err(failure)) => event("error", failure.body()),
        Err(error) => {
            tracing::error!(%error, "the turn ended without an answer");
            event("error", &json!({ "error": error.to_string() }))
        }
    }
}

/// One server-sent event. An unserialisable payload becomes a client error and is logged.
fn event<T: Serialize>(name: &str, body: &T) -> Event {
    match serde_json::to_string(body) {
        Ok(json) => Event::default().event(name).data(json),
        Err(error) => {
            tracing::error!(%error, event = name, "could not serialise a stream event");
            Event::default()
                .event("error")
                .data(json!({ "error": "internal serialisation failure" }).to_string())
        }
    }
}
