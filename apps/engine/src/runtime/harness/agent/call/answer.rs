//! The reply of one step: whether to think, the call, and a second call when only a thought came.

use std::time::Duration;

use super::attempt::ModelCall;
use super::thinking::{self, StepSignals};
use super::thought;
use crate::core::types::agent::thinking::{ThinkingChoice, ThinkingReason};
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::model::{FinishReason, ModelError, ModelResponse};
use crate::runtime::harness::agent::Agent;
use crate::runtime::harness::agent::run::Run;

impl Agent {
    /// Whether the next model call of run thinks.
    pub(in crate::runtime::harness::agent) fn decide_thinking(
        &self,
        run: &Run<'_>,
    ) -> ThinkingChoice {
        let is_tool_result = |message: &Message| message.role == Role::Tool;
        let last_tool_failed = run.tool_runs.last().is_some_and(|tool_run| !tool_run.ok);
        let last_result_empty = run
            .new_turns
            .last()
            .is_some_and(|message| is_tool_result(message) && message.content.trim().is_empty());
        thinking::decide(
            &self.config.thinking,
            &StepSignals {
                answer_only: run.force_answer,
                tool_results: run.new_turns.iter().any(is_tool_result),
                tool_failed: last_tool_failed || last_result_empty,
                input: run.input,
            },
        )
    }

    // thinking and answering share the same token budget. so what happens if the model thinks for
    // so long that nothing is left? we get a beautiful thought and an empty answer. the fix is to
    // ask the same thing again with thinking off.
    /// Calls the model, splits thought from answer. Retries without thinking if thought, no answer.
    pub(in crate::runtime::harness::agent) async fn answer_with_thinking(
        &self,
        run: &mut Run<'_>,
        messages: &[Message],
        thinking: ThinkingChoice,
    ) -> Result<(ModelResponse, Option<String>), ModelError> {
        let (response, thought) = self.answer(run, messages, thinking).await?;
        let said_nothing = response.content.is_empty() && response.tool_calls.is_empty();
        let ran_out = thought.is_some() || response.finish_reason == FinishReason::Length;
        if !(thinking.on && said_nothing && ran_out && self.config.thinking.retry_without) {
            return Ok((response, thought));
        }
        tracing::info!(
            step = run.steps,
            "thinking left no answer; calling again without it"
        );
        let without_thinking = ThinkingChoice {
            on: false,
            reason: ThinkingReason::Retry,
        };
        self.answer(run, messages, without_thinking).await
    }

    /// One reply, with its usage added to run and the thought taken out of its content.
    async fn answer(
        &self,
        run: &mut Run<'_>,
        messages: &[Message],
        thinking: ThinkingChoice,
    ) -> Result<(ModelResponse, Option<String>), ModelError> {
        let call = ModelCall {
            ctx: run.ctx,
            step: run.steps,
            messages,
            answer_only: run.force_answer,
            thinking,
        };
        let mut response = self.call_model(&call, room_for_call(run)).await?;
        run.usage.add(response.usage);
        let (thought, visible) = thought::split(&response.reasoning, &response.content);
        response.content = visible;
        Ok((response, thought))
    }
}

/// The time one call may take. A call that may gather stops at the answer reserve; the answer
/// call has all that is left.
fn room_for_call(run: &Run<'_>) -> Duration {
    if run.force_answer {
        run.ctx.remaining()
    } else {
        run.gather_room()
    }
}
