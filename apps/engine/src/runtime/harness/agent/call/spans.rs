//! The span of a model call: gen_ai and OpenInference fields, for Phoenix.

use tracing::Span;
use tracing::field::Empty;

use super::attempt::ModelCall;
use crate::core::text::cut_bytes;
use crate::core::types::model::{ModelRequest, ModelResponse};
use crate::core::types::safety::redact::json;
use crate::runtime::harness::agent::Agent;

impl Agent {
    /// Span of one attempt: full prompt and reply as JSON, under gen_ai and OpenInference names.
    pub(super) fn model_span(
        &self,
        call: &ModelCall<'_>,
        attempt: u32,
        request: &ModelRequest,
    ) -> Span {
        let limit = self.config.max_span_value_chars;
        let prompt = cut_bytes(&json(&self.traced_messages(&request.messages)), limit);
        tracing::info_span!(
            "llm",
            "gen_ai.operation.name" = "chat",
            "gen_ai.provider.name" = %self.config.provider_name,
            "gen_ai.request.model" = %self.config.model_name,
            "gen_ai.response.model" = Empty,
            "gen_ai.request.max_tokens" = request.max_tokens,
            "gen_ai.request.temperature" = f64::from(request.temperature),
            "gen_ai.usage.input_tokens" = Empty,
            "gen_ai.usage.output_tokens" = Empty,
            "gen_ai.input.messages" = %prompt,
            "gen_ai.output.messages" = Empty,
            "openinference.span.kind" = "LLM",
            "input.value" = %prompt,
            "input.mime_type" = "application/json",
            "output.value" = Empty,
            "output.mime_type" = "application/json",
            "llm.model_name" = Empty,
            "llm.token_count.prompt" = Empty,
            "llm.token_count.completion" = Empty,
            "session.id" = %call.ctx.conversation_id,
            "user.id" = %call.ctx.user_id,
            "sparky.span" = "llm",
            "sparky.tools" = %cut_bytes(&json(&request.tools), limit),
            "sparky.step" = call.step,
            "sparky.attempt" = attempt,
            "sparky.thinking" = request.thinking,
            "sparky.thinking_reason" = call.thinking.reason.as_str(),
            "otel.status_code" = Empty,
            "otel.status_message" = Empty,
        )
    }
}

/// Records the reply, the model that answered and the token counts on a model span.
pub(in crate::runtime::harness::agent) fn record_reply(
    span: &Span,
    response: &ModelResponse,
    limit: usize,
) {
    let model = response.model.as_str();
    span.record("gen_ai.response.model", model);
    span.record("llm.model_name", model);

    let prompt_tokens = i64::from(response.usage.prompt_tokens);
    span.record("gen_ai.usage.input_tokens", prompt_tokens);
    span.record("llm.token_count.prompt", prompt_tokens);

    let completion_tokens = i64::from(response.usage.completion_tokens);
    span.record("gen_ai.usage.output_tokens", completion_tokens);
    span.record("llm.token_count.completion", completion_tokens);

    let shown = cut_bytes(&json(&[response.as_message()]), limit);
    span.record("gen_ai.output.messages", shown.as_str());
    span.record("output.value", shown.as_str());
}
