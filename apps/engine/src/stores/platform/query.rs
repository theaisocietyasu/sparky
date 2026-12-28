//! Platform search: the live sources it publishes, and the search tool run over /api/tools.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::Method;
use serde_json::{Map, Value};

use super::client::{Call, PlatformClient, PlatformError, field};
use crate::core::traits::knowledge::query::SourceQueries;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::knowledge::query::{QueryError, QuerySourceInfo, SearchAnswer, SearchSpec};

/// Name of the search tool on Platform.
const SEARCH_TOOL: &str = "search";

/// Time a request must still have left for a failed search to be sent again.
const RETRY_ROOM: Duration = Duration::from_secs(5);

/// Search run by the platform.
pub struct PlatformQueries {
    client: PlatformClient,
}

impl PlatformQueries {
    /// Wraps a client.
    pub fn new(client: PlatformClient) -> Self {
        Self { client }
    }

    /// Sends a search to Platform once, stopping early when the turn is cancelled.
    async fn send_search(
        &self,
        ctx: &RequestContext,
        args: &Value,
    ) -> Result<Value, SearchFailure> {
        let path = format!("/api/tools/{SEARCH_TOOL}");
        let call = Call::new(Method::POST, &path)
            .body(args)
            .timeout(ctx.remaining());
        tokio::select! {
            () = ctx.cancel.cancelled() => Err(SearchFailure::Cancelled),
            answer = self.client.call(&call) => answer.map_err(SearchFailure::Platform),
        }
    }
}

/// Why one search call gave no answer.
enum SearchFailure {
    /// The turn was cancelled while Platform was searching.
    Cancelled,
    /// Platform refused or did not answer.
    Platform(PlatformError),
}

impl From<SearchFailure> for QueryError {
    fn from(failure: SearchFailure) -> Self {
        match failure {
            SearchFailure::Cancelled => Self::Cancelled,
            SearchFailure::Platform(error) => query_error(error),
        }
    }
}

/// Maps a platform error: a refusal of the arguments goes back to the model, the rest are failures.
fn query_error(error: PlatformError) -> QueryError {
    match error {
        PlatformError::Timeout(budget) => QueryError::Timeout(budget),
        PlatformError::Status {
            status: 400 | 404 | 422,
            message,
        } => QueryError::Rejected(message),
        PlatformError::Status {
            status: 502..=504,
            message,
        } => QueryError::Unavailable(message),
        PlatformError::Transport(_) => {
            QueryError::Unavailable("the connection to Platform broke".into())
        }
        other => QueryError::Store(other.to_string()),
    }
}

// which errors are worth a second try? a dropped connection or a 502 to 504 is usually gone in a
// second. a 400 will be a 400 every time.
/// Whether a failed call may pass when sent again: the connection broke, or a live source was down.
fn is_transient(error: &PlatformError) -> bool {
    matches!(error, PlatformError::Transport(_)) || matches!(error.status(), Some(502..=504))
}

/// The tool named name in a GET /api/tools answer.
fn find_spec(listing: &Value, name: &str) -> Result<SearchSpec, QueryError> {
    let tools: Vec<Value> =
        field(listing, "tools").map_err(|error| QueryError::Store(error.to_string()))?;
    let tool = tools
        .into_iter()
        .find(|tool| tool.get("name").and_then(Value::as_str) == Some(name))
        .ok_or_else(|| {
            QueryError::Store(format!(
                "Platform offers no {name} tool to this token; it needs knowledge:read and the knowledge module on"
            ))
        })?;
    serde_json::from_value(tool).map_err(|error| QueryError::Store(format!("{name} tool: {error}")))
}

#[async_trait]
impl SourceQueries for PlatformQueries {
    async fn sources(&self) -> Result<Vec<QuerySourceInfo>, QueryError> {
        let value = self
            .client
            .call(&Call::new(Method::GET, "/api/asu/queries"))
            .await
            .map_err(query_error)?;
        field(&value, "queries").map_err(|error| QueryError::Store(error.to_string()))
    }

    async fn spec(&self) -> Result<SearchSpec, QueryError> {
        let listing = self
            .client
            .call(&Call::new(Method::GET, "/api/tools"))
            .await
            .map_err(query_error)?;
        find_spec(&listing, SEARCH_TOOL)
    }

    async fn search(
        &self,
        ctx: &RequestContext,
        args: &Map<String, Value>,
    ) -> Result<SearchAnswer, QueryError> {
        let remaining = ctx.remaining();
        if remaining.is_zero() {
            return Err(QueryError::Timeout(remaining));
        }
        let args = Value::Object(args.clone());
        let value = match self.send_search(ctx, &args).await {
            // one retry only, and only if theres still time left for the model to write an
            // answer after it.
            Err(SearchFailure::Platform(error))
                if is_transient(&error) && ctx.remaining() > RETRY_ROOM =>
            {
                tracing::warn!(%error, "search failed for a moment; trying once more");
                self.send_search(ctx, &args).await?
            }
            first => first?,
        };
        field(&value, "result")
            .map_err(|error| QueryError::Store(format!("search result: {error}")))
    }
}
