//! Keeping the turns, recording the outcome, and building the answer.

use super::Agent;
use super::run::Run;
use crate::core::clock::elapsed_ms;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::agent::{AgentError, Answer};
use crate::core::types::conversation::Visibility;
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::model::Usage;
use crate::core::types::safety::policy::ConfirmationRequest;
use crate::core::types::trace::{RunStatus, TraceEvent};

/// Prices are given per this many tokens.
const TOKENS_PER_PRICE: f64 = 1_000_000.0;

/// How a run ended: the status, what to say, and the action it waits on, if any.
pub(super) struct Stop {
    pub(super) status: RunStatus,
    pub(super) text: String,
    pub(super) confirmation: Option<ConfirmationRequest>,
}

impl Stop {
    /// A stop with something to say.
    pub(super) fn new(status: RunStatus, text: impl Into<String>) -> Self {
        Self {
            status,
            text: text.into(),
            confirmation: None,
        }
    }

    /// A stop with nothing to say, where the status explains itself.
    pub(super) fn without_text(status: RunStatus) -> Self {
        Self::new(status, String::new())
    }

    /// Whether the model simply answered: nothing went wrong and nothing waits on the user.
    pub(super) fn is_plain_answer(&self) -> bool {
        self.status == RunStatus::Answered && self.confirmation.is_none()
    }
}

// what do we keep from a turn? only what a person would remember of it: what they asked and what
// sparky said. tool calls and their results are thrown away, they are big, they go stale, and the
// next question can just search again.
/// Whether a turn of this request belongs in the stored conversation.
fn is_said(message: &Message) -> bool {
    match message.role {
        Role::User => true,
        Role::Assistant => message.tool_calls.is_empty() && !message.content.trim().is_empty(),
        Role::System | Role::Tool | Role::Summary => false,
    }
}

impl Agent {
    /// Keeps the turns, records the outcome, builds the answer. Every loop exit goes through here.
    pub(super) async fn conclude(
        &self,
        run: &Run<'_>,
        mut stop: Stop,
    ) -> Result<Answer, AgentError> {
        let said: Vec<Message> = run
            .new_turns
            .iter()
            .filter(|message| is_said(message))
            .cloned()
            .collect();
        // we save before building the answer, so even a turn that failed or got cancelled keeps
        // the question. otherwise the student types "try again" and sparky has no idea what
        // "again" is.
        self.save_turns(run.ctx, &said).await?;
        if stop.text.trim().is_empty() {
            stop.text = stop.status.explain().unwrap_or_default().to_owned();
        }
        Ok(self.build_answer(run, stop))
    }

    /// Appends the turns of this request to the conversation store, when one is configured.
    async fn save_turns(&self, ctx: &RequestContext, turns: &[Message]) -> Result<(), AgentError> {
        if let Some(store) = &self.deps.conversations {
            store
                .append(ctx, turns)
                .await
                .map_err(|error| AgentError::Store(format!("persist: {error}")))?;
        }
        Ok(())
    }

    /// Emits the completion event and builds the answer.
    fn build_answer(&self, run: &Run<'_>, stop: Stop) -> Answer {
        let cost_usd = self.cost_usd(run.usage);
        self.deps.trace.emit(
            run.ctx,
            TraceEvent::Completed {
                status: stop.status.clone(),
                steps: run.steps,
                usage: run.usage,
                cost_usd,
                duration_ms: elapsed_ms(run.started),
            },
        );
        // A public answer never names a memory, whatever the prompt carried.
        let memories = if run.ctx.visibility == Visibility::Public {
            Vec::new()
        } else {
            run.memories_in_prompt.clone()
        };
        Answer {
            text: stop.text,
            sources: run.tool_sources.clone(),
            confirmation: stop.confirmation,
            status: stop.status,
            steps: run.steps,
            tool_runs: run.tool_runs.clone(),
            memories,
            usage: run.usage,
            cost_usd,
        }
    }

    /// What a usage costs in dollars at the configured rates.
    fn cost_usd(&self, usage: Usage) -> f64 {
        let prompt = f64::from(usage.prompt_tokens) * self.config.usd_per_m_prompt;
        let completion = f64::from(usage.completion_tokens) * self.config.usd_per_m_completion;
        (prompt + completion) / TOKENS_PER_PRICE
    }
}
