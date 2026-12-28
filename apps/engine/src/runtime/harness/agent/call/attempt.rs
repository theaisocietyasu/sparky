//! Asking the model until it answers: one attempt after another, within one time limit.

use std::time::{Duration, Instant};

use tracing::{Instrument, Span};

use super::retry::backoff;
use super::spans::record_reply;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::agent::thinking::ThinkingChoice;
use crate::core::types::conversation::message::Message;
use crate::core::types::model::{ModelError, ModelResponse};
use crate::core::types::trace::TraceEvent;
use crate::runtime::harness::agent::Agent;
use crate::runtime::harness::agent::run::elapsed_ms;
use crate::runtime::harness::agent::spans::record_failure;

/// What one model call is asked, the same for every attempt.
pub(super) struct ModelCall<'a> {
    pub(super) ctx: &'a RequestContext,
    pub(super) step: u32,
    pub(super) messages: &'a [Message],
    /// Offer no tools, so the model has to answer.
    pub(super) answer_only: bool,
    pub(super) thinking: ThinkingChoice,
}

impl Agent {
    // one clock for all the attempts together. if every retry got its own fresh timeout, three
    // retries would take three times as long as we promised.
    /// One model call with retries, under cancellation and within room.
    pub(super) async fn call_model(
        &self,
        call: &ModelCall<'_>,
        room: Duration,
    ) -> Result<ModelResponse, ModelError> {
        let until = Instant::now() + room;
        let mut attempt = 0u32;
        loop {
            let error = match self.attempt(call, attempt, until).await {
                Ok(response) => return Ok(response),
                Err(error) => error,
            };
            let retry = error.is_retryable() && attempt < self.config.max_model_retries;
            self.deps.trace.emit(
                call.ctx,
                TraceEvent::ModelError {
                    step: call.step,
                    attempt,
                    error: error.to_string(),
                    retried: retry,
                },
            );
            if !retry {
                return Err(error);
            }
            attempt += 1;
            tokio::time::sleep(backoff(
                attempt,
                call.ctx.request_id,
                call.ctx.remaining(),
                self.config.retry_base_ms,
                self.config.retry_cap_ms,
            ))
            .await;
        }
    }

    /// One attempt under its own span, stopped at until.
    async fn attempt(
        &self,
        call: &ModelCall<'_>,
        attempt: u32,
        until: Instant,
    ) -> Result<ModelResponse, ModelError> {
        let ctx = call.ctx;
        let request = self.model_request(call);
        let started = Instant::now();
        let span = self.model_span(call, attempt, &request);
        let asking = self.relay(ctx, call.step, request).instrument(span.clone());
        // select = whichever finishes first wins. the student cancels, the time runs out, or the
        // model answers.
        let left = until.saturating_duration_since(Instant::now());
        let result = tokio::select! {
            () = ctx.cancel.cancelled() => Err(ModelError::Cancelled),
            finished = tokio::time::timeout(left, asking) => {
                finished.unwrap_or(Err(ModelError::Timeout))
            }
        };
        self.record_attempt(&span, &result);
        if let Ok(response) = &result {
            self.deps.trace.emit(
                ctx,
                TraceEvent::ModelCall {
                    step: call.step,
                    model: response.model.clone(),
                    finish_reason: response.finish_reason,
                    usage: response.usage,
                    duration_ms: elapsed_ms(started),
                    attempt,
                },
            );
        }
        result
    }

    /// Records the reply or the error of an attempt on its span.
    fn record_attempt(&self, span: &Span, result: &Result<ModelResponse, ModelError>) {
        match result {
            Ok(response) => {
                span.record("otel.status_code", "OK");
                record_reply(span, response, self.config.max_span_value_chars);
            }
            Err(error) => record_failure(span, &error.to_string()),
        }
    }
}
