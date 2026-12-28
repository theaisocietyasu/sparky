//! When the loop stops: cancelled, out of time, out of steps, or enough gathered to answer.

use std::time::Duration;

use super::Agent;
use super::run::Run;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::Role;
use crate::core::types::trace::RunStatus;

/// A request keeps at most one part in this many of its time for the answer.
const ANSWER_SHARE: u32 = 4;

impl Agent {
    /// The status the loop stops with before the next step, if any.
    pub(super) fn reached_limit(&self, run: &Run<'_>) -> Option<RunStatus> {
        if run.ctx.cancel.is_cancelled() {
            Some(RunStatus::Cancelled)
        } else if run.ctx.remaining().is_zero() {
            Some(RunStatus::Deadline)
        } else if run.steps >= self.config.max_steps {
            Some(RunStatus::StepLimit)
        } else {
            None
        }
    }

    // why keep time aside at all? a tool heavy question once ran 24 web searches right up to the
    // deadline and then said it took too long. all that reading and zero answer. so now some time
    // always belongs to the answer. the quarter is for short deadlines, where the full reserve
    // would leave nothing to search with.
    /// The time a request keeps for its final answer: the configured reserve, at most a quarter of what is left.
    pub(super) fn reserve_for(&self, ctx: &RequestContext) -> Duration {
        self.config
            .answer_reserve
            .min(ctx.remaining() / ANSWER_SHARE)
    }

    // if no tool has run yet theres nothing to wrap up, so we let it be. otherwise any one of the
    // three limits is enough to say okay stop reading, start answering.
    /// Makes the next step answer once tools have run and the last step, the reserve or the call cap is reached.
    pub(super) fn wrap_up(&self, run: &mut Run<'_>) {
        let gathered = run
            .new_turns
            .iter()
            .any(|message| message.role == Role::Tool);
        if run.force_answer || !gathered {
            return;
        }
        let last_step = run.steps + 1 >= self.config.max_steps;
        let late = run.ctx.remaining() <= run.reserve;
        let spent =
            self.config.max_tool_calls > 0 && run.tool_runs.len() >= self.config.max_tool_calls;
        if last_step || late || spent {
            tracing::info!(
                steps = run.steps,
                tool_calls = run.tool_runs.len(),
                last_step,
                late,
                spent,
                "enough gathered; the next step answers"
            );
            run.force_answer = true;
        }
    }
}
