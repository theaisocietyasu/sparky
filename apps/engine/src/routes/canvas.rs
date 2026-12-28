//! Canvas feed links: save checks and seals a caller's Calendar Feed link; remove deletes it;
//! status says whether a web session has one. The bot calls with the service token, the web chat
//! with its session, which always acts on its own user.

use std::fmt;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::{Json, Router};

use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::core::types::http::canvas::{
    FeedStatus, RemoveFeedRequest, RemoveFeedResponse, SaveFeedRequest, SaveFeedResponse,
};
use crate::core::types::tools::canvas::feed_link;
use crate::routes::failure::{Handled, refuse};
use crate::routes::gate::{Caller, Gate};

/// What the Canvas routes read.
#[derive(Clone)]
pub struct CanvasState {
    /// Tells who is calling.
    pub gate: Gate,
    /// Where links are kept. None when Canvas is off.
    pub feeds: Option<Arc<dyn CanvasFeeds>>,
    /// Hosts a link may point at.
    pub hosts: Vec<String>,
}

impl CanvasState {
    /// The user a request acts for: the body's for the service token, the session's for the web.
    fn require_user(&self, headers: &HeaderMap, claimed: String) -> Result<String, Response> {
        let user = match self.gate.caller(headers)? {
            Caller::Service => claimed,
            Caller::Web(session) => session.user_id,
        };
        if user.trim().is_empty() {
            return Err(refuse(StatusCode::BAD_REQUEST, "user is empty"));
        }
        Ok(user)
    }

    /// The link store, or the answer when Canvas is off.
    fn require_feeds(&self) -> Result<&dyn CanvasFeeds, Response> {
        self.feeds
            .as_deref()
            .ok_or_else(|| refuse(StatusCode::SERVICE_UNAVAILABLE, "Canvas is not enabled"))
    }
}

/// The Canvas feed link routes.
pub fn routes(state: CanvasState) -> Router {
    Router::new()
        .route("/canvas/feed", post(save).get(status))
        .route("/canvas/feed/remove", post(remove))
        .with_state(state)
}

/// Checks and keeps a caller's feed link.
async fn save(
    State(state): State<CanvasState>,
    headers: HeaderMap,
    Json(request): Json<SaveFeedRequest>,
) -> Handled {
    let user = state.require_user(&headers, request.user)?;
    let feeds = state.require_feeds()?;
    let link = feed_link(&request.link, &state.hosts)
        .map_err(|reason| refuse(StatusCode::UNPROCESSABLE_ENTITY, reason))?;
    feeds
        .save(&user, &link)
        .await
        .map_err(|error| store_failed(&error, "save the link"))?;
    Ok(Json(SaveFeedResponse { saved: true }).into_response())
}

/// Removes a caller's feed link.
async fn remove(
    State(state): State<CanvasState>,
    headers: HeaderMap,
    Json(request): Json<RemoveFeedRequest>,
) -> Handled {
    let user = state.require_user(&headers, request.user)?;
    let feeds = state.require_feeds()?;
    let removed = feeds
        .delete(&user)
        .await
        .map_err(|error| store_failed(&error, "remove the link"))?;
    Ok(Json(RemoveFeedResponse { removed }).into_response())
}

/// GET /canvas/feed: whether the signed-in student has a link. Web sessions only.
async fn status(State(state): State<CanvasState>, headers: HeaderMap) -> Handled {
    let session = state.gate.require_session(&headers)?;
    let feeds = state.require_feeds()?;
    let link = feeds
        .load(&session.user_id)
        .await
        .map_err(|error| store_failed(&error, "read the link"))?;
    let linked = link.is_some();
    Ok(Json(FeedStatus { linked }).into_response())
}

/// The 500 for a link store that failed, logged. action completes the sentence "could not ...".
fn store_failed(error: &impl fmt::Display, action: &str) -> Response {
    tracing::error!(%error, "Canvas feed store: could not {action}");
    refuse(
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("could not {action}"),
    )
}
