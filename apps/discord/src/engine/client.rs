//! Typed HTTP client for the engine endpoints the bot calls. Service token auth.

use std::time::Duration;

use futures::StreamExt;
use opentelemetry::trace::TraceContextExt;
use secrecy::{ExposeSecret, SecretString};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tokio::sync::mpsc::UnboundedSender;
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::core::types::{
    ChatRequest, ChatResponse, ConfirmRequest, ERROR_BODY_CHARS, EngineError, ForgetRequest,
    ForgetResponse, MemoryList, MemoryRequest, OutgoingList, RemoveFeedRequest, RemoveFeedResponse,
    ResetRequest, ResetResponse, SaveFeedRequest, SaveFeedResponse, SentRequest, Update,
};
use crate::engine::sse::{decode, drain_frames, take_complete};

/// HTTP client bound to one engine.
#[derive(Debug, Clone)]
pub struct EngineClient {
    http: reqwest::Client,
    base_url: String,
    token: SecretString,
}

impl EngineClient {
    /// Builds a client for base_url. request_timeout must exceed the engine request budget.
    pub fn new(
        base_url: &str,
        token: SecretString,
        connect_timeout: Duration,
        request_timeout: Duration,
    ) -> Result<Self, EngineError> {
        let http = reqwest::Client::builder()
            .connect_timeout(connect_timeout)
            .timeout(request_timeout)
            .build()?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            token,
        })
    }

    /// Answers a held action. The engine runs it and carries on, or drops it.
    pub async fn confirm(&self, request: &ConfirmRequest) -> Result<ChatResponse, EngineError> {
        self.post("/confirm", request).await
    }

    /// Ends the open conversations of a user in one channel.
    pub async fn reset(&self, request: &ResetRequest) -> Result<ResetResponse, EngineError> {
        self.post("/conversation/reset", request).await
    }

    /// Lists what the engine remembers about a user, numbered from 1.
    pub async fn memories(&self, request: &MemoryRequest) -> Result<MemoryList, EngineError> {
        self.post("/memories/list", request).await
    }

    /// Forgets one memory by number, or every memory without one. 404 for an unknown number.
    pub async fn forget(&self, request: &ForgetRequest) -> Result<ForgetResponse, EngineError> {
        self.post("/memories/forget", request).await
    }

    /// Keeps the caller's Canvas calendar feed link.
    pub async fn save_canvas_feed(
        &self,
        request: &SaveFeedRequest,
    ) -> Result<SaveFeedResponse, EngineError> {
        self.post("/canvas/feed", request).await
    }

    /// Removes the caller's Canvas calendar feed link.
    pub async fn remove_canvas_feed(
        &self,
        request: &RemoveFeedRequest,
    ) -> Result<RemoveFeedResponse, EngineError> {
        self.post("/canvas/feed/remove", request).await
    }

    /// Notifications waiting to be sent as direct messages.
    pub async fn fetch_outgoing(&self) -> Result<OutgoingList, EngineError> {
        let response = self
            .http
            .get(format!("{}/notifications/outgoing", self.base_url))
            .bearer_auth(self.token.expose_secret())
            .send()
            .await?;
        read_json(response).await
    }

    /// Tells the engine these notifications are done with.
    pub async fn mark_sent(&self, request: &SentRequest) -> Result<(), EngineError> {
        let response = self.request("/notifications/sent", request).send().await?;
        if response.status().is_success() {
            return Ok(());
        }
        Err(read_status_error(response).await)
    }

    /// A POST of a JSON body to path, with the service token and the current traceparent.
    fn request<B: Serialize + ?Sized>(&self, path: &str, body: &B) -> reqwest::RequestBuilder {
        let builder = self
            .http
            .post(format!("{}{path}", self.base_url))
            .bearer_auth(self.token.expose_secret())
            .json(body);
        match current_traceparent() {
            Some(traceparent) => builder.header("traceparent", traceparent),
            None => builder,
        }
    }

    /// Posts a JSON body and reads a JSON reply.
    async fn post<B: Serialize, R: DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<R, EngineError> {
        let response = self.request(path, body).send().await?;
        read_json(response).await
    }

    /// Runs one chat turn, reporting progress on update_sender. Sends exactly one Answer or Failed last.
    pub async fn chat_stream(&self, request: &ChatRequest, update_sender: UnboundedSender<Update>) {
        if let Err(error) = self.relay_stream(request, &update_sender).await {
            // A send error means the watcher has dropped the receiver.
            let _ = update_sender.send(Update::Failed(error));
        }
    }

    /// Passes on every update of the stream. An error means it ended before the outcome came.
    async fn relay_stream(
        &self,
        request: &ChatRequest,
        update_sender: &UnboundedSender<Update>,
    ) -> Result<(), EngineError> {
        let response = self.request("/chat/stream", request).send().await?;
        if !response.status().is_success() {
            return Err(read_status_error(response).await);
        }

        // the network cuts the stream wherever it wants, in the middle of an event or even in the
        // middle of an emoji. so collect the bytes and only take out what is complete.
        let mut pending = Vec::new();
        let mut body = response.bytes_stream();
        let mut answered = false;
        while let Some(chunk) = body.next().await {
            let chunk = match chunk {
                Ok(bytes) => bytes,
                Err(_) if answered => return Ok(()),
                Err(error) => return Err(error.into()),
            };
            pending.extend_from_slice(&chunk);
            let mut complete = take_complete(&mut pending);
            for (name, data) in drain_frames(&mut complete) {
                let Some(update) = decode(&name, &data) else {
                    continue;
                };
                if !matches!(update, Update::Progress(_)) {
                    answered = true;
                }
                let _ = update_sender.send(update);
            }
        }
        if !answered {
            return Err(EngineError::Transport(
                "the engine closed the stream without answering".into(),
            ));
        }
        Ok(())
    }
}

// a call that never got a full answer. with this, a plain ? is enough everywhere above.
impl From<reqwest::Error> for EngineError {
    fn from(error: reqwest::Error) -> Self {
        Self::Transport(error.to_string())
    }
}

/// The error for a response with a failure status: that status and the start of its body.
async fn read_status_error(response: reqwest::Response) -> EngineError {
    let status = response.status().as_u16();
    let body = response
        .text()
        .await
        .unwrap_or_else(|error| format!("unreadable body: {error}"));
    EngineError::Status {
        status,
        body: body.chars().take(ERROR_BODY_CHARS).collect(),
    }
}

/// The JSON body of a reply, or the status and the start of the body when it failed.
async fn read_json<R: DeserializeOwned>(response: reqwest::Response) -> Result<R, EngineError> {
    if !response.status().is_success() {
        return Err(read_status_error(response).await);
    }
    let body = response.text().await?;
    serde_json::from_str(&body)
        .map_err(|error| EngineError::Transport(format!("bad body: {error}")))
}

// this header connects our trace with the one of the engine. so in phoenix you see one tree, from
// the discord message down to the tool call, and not two that have nothing to do with each other.
/// W3C traceparent for the current span, if tracing is exporting.
pub fn current_traceparent() -> Option<String> {
    let context = tracing::Span::current().context();
    let span = context.span();
    let span_context = span.span_context();
    span_context.is_valid().then(|| {
        format!(
            "00-{}-{}-{:02x}",
            span_context.trace_id(),
            span_context.span_id(),
            span_context.trace_flags().to_u8()
        )
    })
}
