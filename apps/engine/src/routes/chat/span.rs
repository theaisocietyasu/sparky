//! The span a chat turn runs under: its parent, what it records, and how it ended.

use axum::http::HeaderMap;
use opentelemetry::trace::{SpanContext, SpanId, TraceContextExt, TraceFlags, TraceId, TraceState};
use tracing::Span;
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::core::types::http::chat::ChatResponse;
use crate::routes::failure::Failure;

/// Characters of the answer the span keeps.
const MAX_ANSWER_CHARS: usize = 4_000;

// a macro and not a function, because tracing wants the span name written out in the code.
/// The span a request runs under, carrying attributes both trace UIs read. Records answer, outcome.
macro_rules! turn_span {
    ($name:literal, $request:expr) => {
        tracing::info_span!(
            $name,
            "openinference.span.kind" = "CHAIN",
            "input.value" = %$request.message,
            "output.value" = tracing::field::Empty,
            "user.id" = %$request.user_id,
            "session.id" = tracing::field::Empty,
            "otel.status_code" = tracing::field::Empty,
            "otel.status_message" = tracing::field::Empty,
        )
    };
}
pub(super) use turn_span;

/// Parses a W3C traceparent header into a remote parent context.
pub fn parse_traceparent(value: &str) -> Option<opentelemetry::Context> {
    let mut parts = value.trim().split('-');
    let _version = parts.next()?;
    let trace_id = TraceId::from_hex(parts.next()?).ok()?;
    let span_id = SpanId::from_hex(parts.next()?).ok()?;
    let flags = TraceFlags::new(u8::from_str_radix(parts.next()?, 16).ok()?);
    let remote = SpanContext::new(trace_id, span_id, flags, true, TraceState::default());
    remote
        .is_valid()
        .then(|| opentelemetry::Context::new().with_remote_span_context(remote))
}

/// Parents span to the traceparent header of the caller, when it carries a valid one.
pub(super) fn adopt_parent(span: &Span, headers: &HeaderMap) {
    let Some(value) = headers.get("traceparent") else {
        return;
    };
    let Some(parent) = value.to_str().ok().and_then(parse_traceparent) else {
        tracing::debug!("traceparent unreadable; ignored");
        return;
    };
    if let Err(error) = span.set_parent(parent) {
        tracing::debug!(%error, "traceparent ignored");
    }
}

/// Records how a turn ended on the span it ran under.
pub(super) fn record_outcome(span: &Span, outcome: &Result<ChatResponse, Failure>) {
    match outcome {
        Ok(answer) => {
            let text: String = answer.text.chars().take(MAX_ANSWER_CHARS).collect();
            span.record("session.id", answer.conversation_id.to_string().as_str());
            span.record("output.value", text.as_str());
            span.record("otel.status_code", "OK");
        }
        Err(failure) => {
            span.record("otel.status_code", "ERROR");
            span.record("otel.status_message", failure.body().error.as_str());
        }
    }
}
