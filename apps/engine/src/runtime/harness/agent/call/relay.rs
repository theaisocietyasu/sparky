//! A streaming model call relayed live: reasoning as thinking, answer as draft, guardrail checked.

// we stream before we know how the step ends. thats the tricky bit. the model can write "let me
// check that" and then call a tool, so the text we already showed was never the answer. in that
// case we take the draft back.

use tokio::sync::mpsc::unbounded_channel;

use super::draft::{Draft, Release};
use crate::core::types::agent::context::RequestContext;
use crate::core::types::model::{ModelDelta, ModelError, ModelRequest, ModelResponse};
use crate::core::types::safety::guardrail::{Stage, Verdict};
use crate::core::types::safety::redact::truncate;
use crate::core::types::trace::TraceEvent;
use crate::runtime::harness::agent::Agent;

impl Agent {
    /// Runs one completion. When streaming, output shows live; a draft not kept withdraws.
    pub(super) async fn relay(
        &self,
        ctx: &RequestContext,
        step: u32,
        request: ModelRequest,
    ) -> Result<ModelResponse, ModelError> {
        if !self.config.stream {
            return self.deps.model.generate(ctx, request).await;
        }
        let (delta_sender, mut deltas) = unbounded_channel();
        let mut draft = Draft::new(self.config.stream_block_chars);
        let call = self.deps.model.stream(ctx, request, delta_sender);
        tokio::pin!(call);
        let result = loop {
            tokio::select! {
                biased;
                Some(delta) = deltas.recv() => {
                    self.show_delta(ctx, step, &mut draft, delta).await;
                }
                result = &mut call => break result,
            }
        };
        // the call can finish while a few last pieces are still sitting in the channel. empty it,
        // or the draft misses its ending.
        while let Ok(delta) = deltas.try_recv() {
            self.show_delta(ctx, step, &mut draft, delta).await;
        }
        let is_answer = result
            .as_ref()
            .is_ok_and(|response| response.tool_calls.is_empty());
        if !is_answer {
            self.withdraw(ctx, step, &draft);
        }
        result
    }

    /// Adds one piece of the reply to the draft and shows whatever became ready.
    async fn show_delta(
        &self,
        ctx: &RequestContext,
        step: u32,
        draft: &mut Draft,
        delta: ModelDelta,
    ) {
        for release in draft.push(delta) {
            self.show(ctx, step, draft, release).await;
        }
    }

    /// Takes back whatever answer text was shown so far.
    fn withdraw(&self, ctx: &RequestContext, step: u32, draft: &Draft) {
        if draft.shown() {
            self.deps
                .trace
                .emit(ctx, TraceEvent::AnswerDraftCleared { step });
        }
    }

    /// Shows one release. A refused answer block withdraws the draft and ends this call's showing.
    async fn show(&self, ctx: &RequestContext, step: u32, draft: &mut Draft, release: Release) {
        let limit = self.config.max_span_value_chars;
        let event = match release {
            Release::Reasoning(text) => TraceEvent::ModelReasoning {
                step,
                text: truncate(&text, limit),
            },
            Release::Thought(text) => TraceEvent::ModelThought {
                step,
                text: truncate(&text, limit),
            },
            Release::Answer(text) => {
                let Some(text) = self.checked_draft(ctx, text).await else {
                    self.withdraw(ctx, step, draft);
                    draft.withhold();
                    return;
                };
                TraceEvent::AnswerDraft {
                    step,
                    text: truncate(&text, limit),
                }
            }
        };
        self.deps.trace.emit(ctx, event);
    }

    // why check every draft and not only the final text? because by the time the final check runs
    // the student already read it.
    /// A draft the guardrail lets through, redacted when it asks for that. None when refused.
    async fn checked_draft(&self, ctx: &RequestContext, text: String) -> Option<String> {
        let Some(guardrail) = &self.deps.guardrail else {
            return Some(text);
        };
        match guardrail.check(ctx, Stage::Answer, &text).await {
            Verdict::Pass => Some(text),
            Verdict::Redact { text, .. } => Some(text),
            Verdict::Block { .. } => None,
        }
    }
}
