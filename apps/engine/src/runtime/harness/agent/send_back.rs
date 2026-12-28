//! The two chances to send a finished answer back: to the sandbox, or to search.

use super::Agent;
use super::conclude::Stop;
use super::run::Run;
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::tools::{SANDBOX, SEARCH};
use crate::core::types::trace::TraceEvent;

impl Agent {
    /// Spends one more step on the sandbox when a tool failed and the sandbox was not tried.
    pub(super) fn send_to_sandbox(&self, run: &mut Run<'_>, stop: &Stop) -> bool {
        let line = self.prompt.sandbox_retry_line.trim();
        if line.is_empty() || run.force_answer || run.sent_to_sandbox || !stop.is_plain_answer() {
            return false;
        }
        let tool_failed = run.tool_runs.iter().any(|tool_run| !tool_run.ok);
        let sandbox_used = run
            .tool_runs
            .iter()
            .any(|tool_run| tool_run.tool == SANDBOX);
        if !tool_failed || sandbox_used || !self.has_tool(SANDBOX) {
            return false;
        }
        run.sent_to_sandbox = true;
        run.new_turns.push(Message::system(line));
        tracing::info!(
            steps = run.steps,
            "a tool failed and the sandbox was not tried; the run goes back for one more step"
        );
        true
    }

    /// Withdraws an answer written without tools and sends the run to search when it needs a look.
    pub(super) async fn send_to_search(&self, run: &mut Run<'_>, stop: &Stop) -> bool {
        let Some(grounding) = self.grounding.as_deref() else {
            return false;
        };
        let line = grounding.retry_line();
        if line.is_empty() || run.force_answer || run.sent_to_search || !stop.is_plain_answer() {
            return false;
        }
        // if it used any tool this turn it did look something up, so we trust it.
        let looked_something_up = !run.tool_runs.is_empty();
        if looked_something_up || stop.text.trim().is_empty() || !self.has_tool(SEARCH) {
            return false;
        }
        // set this before the check runs, not after. if the check itself fails we still dont want
        // to end up here again.
        run.sent_to_search = true;
        if !grounding.wants_look(run.ctx, run.input, &stop.text).await {
            return false;
        }
        withdraw_answer(run);
        self.deps
            .trace
            .emit(run.ctx, TraceEvent::AnswerDraftCleared { step: run.steps });
        run.new_turns.push(Message::system(line));
        tracing::info!(
            steps = run.steps,
            "an answer used no tools and needs a look; the run goes back to search"
        );
        true
    }
}

// take its first answer out of the turn. if we leave it there the model reads its own guess and
// just repeats it with more confidence.
/// Drops the answer the model just wrote from the turns of this request.
fn withdraw_answer(run: &mut Run<'_>) {
    let ends_with_answer = run
        .new_turns
        .last()
        .is_some_and(|message| message.role == Role::Assistant && message.tool_calls.is_empty());
    if ends_with_answer {
        run.new_turns.pop();
    }
}
