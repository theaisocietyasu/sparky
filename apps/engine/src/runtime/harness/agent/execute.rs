//! Running the tool calls a step was allowed, and handing their results back to the model.

use std::time::{Duration, Instant};

use futures::future::join_all;
use tracing::field::Empty;
use tracing::{Instrument, Span};

use super::Agent;
use super::conclude::Stop;
use super::run::{Run, ToolOutcome};
use super::spans::record_failure;
use super::step::StepOutcome;
use crate::core::clock::elapsed_ms;
use crate::core::text::cut_bytes;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::{Message, ToolCall};
use crate::core::types::safety::redact::{masked, redact, redact_text};
use crate::core::types::tools::{RiskClass, ToolError};
use crate::core::types::trace::{RunStatus, TraceEvent};

/// Characters of a tool result kept in a trace record.
const TRACE_RESULT_CHARS: usize = 2_000;
/// Characters of a tool result kept on its span.
const SPAN_RESULT_CHARS: usize = 4_000;

/// What the user reads when the model keeps making the same calls.
const STALLED_TEXT: &str = "I kept repeating the same steps without getting further. Try \
                            rephrasing, or ask for something more specific.";

/// What the model reads in place of the result of a call it already made.
const REPEATED_CALL: &str = "already called with these exact arguments earlier in this \
                             conversation; use that result or answer the user";

impl Agent {
    /// Runs allowed calls. Repeats are refused and reported; an all-repeat step stalls the run.
    pub(super) async fn execute(&self, run: &mut Run<'_>, allowed: Vec<ToolCall>) -> StepOutcome {
        let asked = allowed.len();
        let fresh = drop_repeats(run, allowed);
        // every call it asked for was one it already made, so its going in circles. first time we
        // take the tools away and make it answer. if it still does it after that, we stop.
        if fresh.is_empty() && asked > 0 {
            if run.force_answer {
                return StepOutcome::Stop(Stop::new(RunStatus::Stalled, STALLED_TEXT));
            }
            run.force_answer = true;
            return StepOutcome::Continue;
        }

        let outcomes = self.run_calls(run, &fresh).await;
        for (index, (call, outcome)) in fresh.iter().zip(outcomes).enumerate() {
            let content = run.record_tool(&call.name, outcome);
            let content = self
                .store_long_result(run, index, &call.name, content)
                .await;
            run.new_turns
                .push(Message::tool_result(&call.id, &call.name, content));
        }
        StepOutcome::Continue
    }

    // normally we run all calls of a step together, why wait for search 1 before starting search
    // 2? but some tools care about order (write a file, then read it), so if even one of them is
    // like that the whole step goes one by one.
    /// Runs the calls in parallel, or one at a time when any of them is sequential.
    async fn run_calls(&self, run: &Run<'_>, calls: &[ToolCall]) -> Vec<ToolOutcome> {
        if calls.iter().any(|call| self.is_sequential(call)) {
            let mut outcomes = Vec::with_capacity(calls.len());
            for call in calls {
                // the room is read again for every call, the one before it used some up.
                let room = run.gather_room();
                outcomes.push(self.run_tool(run.ctx, run.steps, call, room).await);
            }
            return outcomes;
        }
        let room = run.gather_room();
        let running = calls
            .iter()
            .map(|call| self.run_tool(run.ctx, run.steps, call, room));
        join_all(running).await
    }

    /// Whether the tool of a call must not run beside another.
    fn is_sequential(&self, call: &ToolCall) -> bool {
        self.deps
            .tools
            .get(&call.name)
            .is_some_and(|tool| tool.definition().sequential)
    }

    /// Runs one tool call under its timeout and within room, tracing it.
    pub(super) async fn run_tool(
        &self,
        ctx: &RequestContext,
        step: u32,
        call: &ToolCall,
        room: Duration,
    ) -> ToolOutcome {
        let Some(tool) = self.deps.tools.get(&call.name) else {
            let missing = ToolError::Failed(format!("no tool named {}", call.name));
            return ToolOutcome {
                result: Err(missing),
                sources: Vec::new(),
            };
        };
        let risk = tool.definition().risk;
        let arguments = redact(&call.arguments);
        self.deps.trace.emit(
            ctx,
            TraceEvent::ToolStarted {
                step,
                call_id: call.id.clone(),
                tool: call.name.clone(),
                arguments: arguments.clone(),
            },
        );

        let span = tool_span(ctx, step, call, &arguments, risk);
        let started = Instant::now();
        let outcome = self
            .call_within(ctx, tool.as_ref(), call, room)
            .instrument(span.clone())
            .await;
        self.deps.trace.emit(
            ctx,
            TraceEvent::ToolCall {
                step,
                call_id: call.id.clone(),
                tool: call.name.clone(),
                arguments,
                result: match &outcome.result {
                    Ok(text) => Ok(traced_result(risk, text, TRACE_RESULT_CHARS)),
                    Err(error) => Err(error.to_string()),
                },
                duration_ms: elapsed_ms(started),
            },
        );
        record_result(&span, risk, &outcome.result);
        outcome
    }

    /// Calls a tool until it answers, its time is up, or the turn is cancelled.
    async fn call_within(
        &self,
        ctx: &RequestContext,
        tool: &dyn Tool,
        call: &ToolCall,
        room: Duration,
    ) -> ToolOutcome {
        // a slow tool can ask for more time than the default, but never more than the turn has
        // left.
        let declared = tool
            .definition()
            .timeout_secs
            .map_or(self.config.tool_timeout, Duration::from_secs);
        let limit = declared.min(room);
        let running = tool.call(ctx, call.arguments.clone());
        let output = tokio::select! {
            () = ctx.cancel.cancelled() => Err(ToolError::Cancelled),
            finished = tokio::time::timeout(limit, running) => {
                finished.unwrap_or(Err(ToolError::Timeout))
            }
        };
        match output {
            Ok(output) => ToolOutcome {
                result: Ok(output.content),
                sources: output.sources,
            },
            Err(error) => ToolOutcome {
                result: Err(error),
                sources: Vec::new(),
            },
        }
    }

    // a tool result can be huge, like a whole club directory. if we paste all of it the prompt is
    // gone. if we cut it, "how many clubs are there" gets a wrong count. so we do neither: save
    // the full thing to a file, show the top, and tell the model how to grep the rest.
    /// Writes a result too long to carry to the workspace, and returns its head and the path.
    async fn store_long_result(
        &self,
        run: &Run<'_>,
        index: usize,
        tool: &str,
        content: String,
    ) -> String {
        let limit = self.config.tool_result_to_file_chars;
        if limit == 0 || content.chars().count() <= limit {
            return content;
        }
        let Some(sandbox) = &self.deps.sandbox else {
            return content;
        };
        let session = workspace_session(run.ctx);
        let name = format!("{tool}-{}-{index}.txt", run.steps);
        match sandbox
            .put(run.ctx, &session, &name, content.as_bytes())
            .await
        {
            Ok(path) => {
                self.deps.trace.emit(
                    run.ctx,
                    TraceEvent::ToolResultStored {
                        step: run.steps,
                        tool: tool.to_owned(),
                        path: path.clone(),
                        bytes: content.len(),
                    },
                );
                stored_result_text(&content, &path, &session, limit)
            }
            Err(error) => {
                // could not save it to a file? fine, carry the whole text. a big prompt is better
                // than losing the result.
                tracing::warn!(%error, tool, "could not offload the tool result; it is carried whole");
                content
            }
        }
    }
}

// same tool + same arguments = same answer, so we dont run it again. but we cant just drop it
// silently either, every tool call has to get a result back or the chat format breaks. so it gets
// a note instead.
/// The calls that did not run yet in this conversation. A repeat is answered with a notice.
fn drop_repeats(run: &mut Run<'_>, calls: Vec<ToolCall>) -> Vec<ToolCall> {
    let mut fresh = Vec::with_capacity(calls.len());
    for call in calls {
        let key = format!("{}:{}", call.name, call.arguments);
        if run.seen_calls.insert(key) {
            fresh.push(call);
        } else {
            run.new_turns
                .push(Message::tool_result(&call.id, &call.name, REPEATED_CALL));
        }
    }
    fresh
}

/// The workspace session a conversation's tool results are written to, one per conversation.
pub(super) fn workspace_session(ctx: &RequestContext) -> String {
    format!("turn{}", ctx.conversation_id.simple())
}

/// The first head characters of content, and where the whole of it now is.
fn stored_result_text(content: &str, path: &str, session: &str, head: usize) -> String {
    let shown: String = content.chars().take(head).collect();
    let lines = content.lines().count();
    let bytes = content.len();
    format!(
        "{shown}\n\n[{bytes} bytes, {lines} lines. Only the first {head} characters are above. \
         The whole result is in the sandbox workspace at {path}. Counting, listing every item, \
         or finding one entry needs all of it: read it with run_sandbox, session {session}, for \
         example grep -c SUBJECT {path}, grep -i SUBJECT {path}, or sed -n 1,40p {path}]"
    )
}

/// The span a tool call runs under, with GenAI and OpenInference fields for Phoenix.
fn tool_span(
    ctx: &RequestContext,
    step: u32,
    call: &ToolCall,
    arguments: &serde_json::Value,
    risk: RiskClass,
) -> Span {
    tracing::info_span!(
        "tool",
        "gen_ai.operation.name" = "execute_tool",
        "gen_ai.tool.name" = %call.name,
        "gen_ai.tool.call.id" = %call.id,
        "gen_ai.tool.call.arguments" = %arguments,
        "gen_ai.tool.call.result" = Empty,
        "openinference.span.kind" = "TOOL",
        "tool.name" = %call.name,
        "tool.call_id" = %call.id,
        "input.value" = %arguments,
        "output.value" = Empty,
        "session.id" = %ctx.conversation_id,
        "user.id" = %ctx.user_id,
        "sparky.step" = step,
        "sparky.risk" = ?risk,
        "otel.status_code" = Empty,
        "otel.status_message" = Empty,
    )
}

/// Records a tool result and its status on the tool span.
fn record_result(span: &Span, risk: RiskClass, result: &Result<String, ToolError>) {
    let shown = match result {
        Ok(text) => traced_result(risk, text, SPAN_RESULT_CHARS),
        Err(error) => format!("error: {error}"),
    };
    span.record("gen_ai.tool.call.result", shown.as_str());
    span.record("output.value", shown.as_str());
    match result {
        Ok(_) => {
            span.record("otel.status_code", "OK");
        }
        Err(error) => record_failure(span, &error.to_string()),
    }
}

// traces are read by moderators. a students canvas data should never be in there, so anything
// read from a signed in account is masked whole, not just cleaned up.
/// What a trace or span records for a tool result: masked when authenticated, else redacted and cut.
fn traced_result(risk: RiskClass, content: &str, limit: usize) -> String {
    if risk == RiskClass::ReadAuthenticated {
        masked(content)
    } else {
        cut_bytes(&redact_text(content), limit)
    }
}
