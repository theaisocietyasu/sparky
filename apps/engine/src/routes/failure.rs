//! How a route says no: a short refusal in plain text, or a Failure with the request id.

use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use crate::core::types::agent::AgentError;
use crate::core::types::http::chat::ErrorBody;
use crate::core::types::model::ModelError;

/// What a handler returns: the answer, or the response that refuses the call. The caller gets
/// whichever it is, so a handler can use ? on every check it makes.
pub type Handled = Result<Response, Response>;

/// What a caller hears about a conversation that is not theirs, whether or not it exists.
pub const NO_SUCH_CONVERSATION: &str = "no such conversation";

/// A refusal in plain text.
pub(crate) fn refuse(status: StatusCode, reason: impl Into<String>) -> Response {
    (status, reason.into()).into_response()
}

/// A turn that could not produce an answer.
pub(crate) struct Failure {
    status: StatusCode,
    body: ErrorBody,
}

impl Failure {
    /// A failure with this status and message for the request.
    pub(crate) fn new(status: StatusCode, request_id: Uuid, error: &str) -> Self {
        Self {
            status,
            body: ErrorBody {
                request_id,
                error: error.to_owned(),
                status: Some(status.as_u16()),
            },
        }
    }

    /// The 503 for something we need that did not answer. The caller is told only that.
    pub(crate) fn unavailable(request_id: Uuid, reason: &str) -> Self {
        Self::new(StatusCode::SERVICE_UNAVAILABLE, request_id, reason)
    }

    // the details go to our log, the student gets one short sentence and the request id. with
    // that id we can find the rest.
    /// The failure an agent error maps to, logged with the request it ended.
    pub(crate) fn from_agent(request_id: Uuid, error: AgentError) -> Self {
        match error {
            AgentError::Model(ModelError::Busy) => {
                tracing::warn!(request_id = %request_id, "model at capacity");
                Self::unavailable(request_id, "the model is at capacity")
            }
            AgentError::Model(error) => {
                tracing::error!(%error, request_id = %request_id, "model failed");
                Self::new(
                    StatusCode::BAD_GATEWAY,
                    request_id,
                    "the model is unavailable",
                )
            }
            AgentError::Store(error) => {
                tracing::error!(%error, request_id = %request_id, "store failed");
                Self::unavailable(request_id, "a store is unavailable")
            }
        }
    }

    /// The body sent to the caller.
    pub(crate) fn body(&self) -> &ErrorBody {
        &self.body
    }
}

impl From<Failure> for Response {
    fn from(failure: Failure) -> Self {
        failure.into_response()
    }
}

impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        (self.status, Json(self.body)).into_response()
    }
}
