//! The span one request runs under, and what is recorded on it when the request ends.

use opentelemetry::trace::{TraceContextExt, TraceId};
use tracing::Span;
use tracing::field::Empty;
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::core::types::agent::context::RequestContext;
use crate::core::types::agent::{AgentError, Answer};
use crate::core::types::safety::redact::truncate;
use crate::core::types::trace::RunStatus;

// the two spans below are the same except for the name. tracing wants the name and every field
// written out at compile time, so a shared helper would have to be a macro, and thats harder to
// read than two copies.
/// The span of a new question. The openinference fields are read by the Phoenix trace UI.
pub(super) fn run_span(ctx: &RequestContext, asked: &str) -> Span {
    tracing::info_span!(
        "agent.run",
        "gen_ai.operation.name" = "invoke_agent",
        "gen_ai.agent.name" = "sparky",
        "openinference.span.kind" = "CHAIN",
        "input.value" = %asked,
        "output.value" = Empty,
        "session.id" = %ctx.conversation_id,
        "user.id" = %ctx.user_id,
        "sparky.request_id" = %ctx.request_id,
        "sparky.tenant_id" = %ctx.tenant_id,
        "sparky.input" = %asked,
        "sparky.output" = Empty,
        "sparky.status" = Empty,
        "otel.status_code" = Empty,
        "otel.status_message" = Empty,
    )
}

/// The span of an approved action, which has a tool name where a question has its text.
pub(super) fn resume_span(ctx: &RequestContext, tool: &str) -> Span {
    tracing::info_span!(
        "agent.resume",
        "gen_ai.operation.name" = "invoke_agent",
        "gen_ai.agent.name" = "sparky",
        "openinference.span.kind" = "CHAIN",
        "input.value" = %tool,
        "output.value" = Empty,
        "session.id" = %ctx.conversation_id,
        "user.id" = %ctx.user_id,
        "sparky.request_id" = %ctx.request_id,
        "sparky.tenant_id" = %ctx.tenant_id,
        "sparky.input" = %tool,
        "sparky.output" = Empty,
        "sparky.status" = Empty,
        "otel.status_code" = Empty,
        "otel.status_message" = Empty,
    )
}

/// Records the answer and how the run ended on the span it ran under.
pub(super) fn record_outcome(span: &Span, result: &Result<Answer, AgentError>, limit: usize) {
    match result {
        Ok(answer) => {
            let text = truncate(&answer.text, limit);
            let status = format!("{:?}", answer.status);
            span.record("sparky.output", text.as_str());
            span.record("output.value", text.as_str());
            span.record("sparky.status", status.as_str());
            if matches!(answer.status, RunStatus::Error | RunStatus::Blocked) {
                record_failure(span, &status);
            } else {
                span.record("otel.status_code", "OK");
            }
        }
        Err(error) => record_failure(span, &error.to_string()),
    }
}

/// Marks a span failed, with the reason.
pub(super) fn record_failure(span: &Span, reason: &str) {
    span.record("otel.status_code", "ERROR");
    span.record("otel.status_message", reason);
}

/// The OpenTelemetry trace id of the current span, or None when no span is exported.
pub(super) fn current_trace_id() -> Option<String> {
    let trace_id = Span::current().context().span().span_context().trace_id();
    (trace_id != TraceId::INVALID).then(|| trace_id.to_string())
}
