//! One request from start to end: a new question, or an action the caller just approved.

use tracing::Instrument;

use super::Agent;
use super::conclude::Stop;
use super::run::{Inputs, Run};
use super::spans::{current_trace_id, record_outcome, resume_span, run_span};
use super::step::StepOutcome;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::agent::{AgentError, Answer};
use crate::core::types::conversation::message::{Message, ToolCall};
use crate::core::types::model::ModelError;
use crate::core::types::safety::policy::PendingAction;
use crate::core::types::safety::redact::truncate;
use crate::core::types::trace::{RunStatus, TraceEvent};

impl Agent {
    /// Runs one user message to completion; one CHAIN span per request, conversation as session.
    pub async fn run(&self, ctx: &RequestContext, input: &str) -> Result<Answer, AgentError> {
        let limit = self.config.max_span_value_chars;
        let span = run_span(ctx, &truncate(input, limit));
        let result = self.run_turn(ctx, input).instrument(span.clone()).await;
        record_outcome(&span, &result, limit);
        result
    }

    /// Runs an action the caller approved and carries on to an answer.
    pub async fn resume(
        &self,
        ctx: &RequestContext,
        pending: PendingAction,
    ) -> Result<Answer, AgentError> {
        let span = resume_span(ctx, &pending.action.tool);
        let result = self
            .resume_turn(ctx, pending)
            .instrument(span.clone())
            .await;
        record_outcome(&span, &result, self.config.max_span_value_chars);
        result
    }

    /// A new question: load what we know, then loop.
    async fn run_turn(&self, ctx: &RequestContext, input: &str) -> Result<Answer, AgentError> {
        let mut run = Run::new(ctx, input, vec![Message::user(input)], 1);
        run.reserve = self.reserve_for(ctx);
        self.deps.trace.emit(
            ctx,
            TraceEvent::RequestStarted {
                input: input.to_owned(),
                tenant_id: ctx.tenant_id.clone(),
                user_id: ctx.user_id.clone(),
                trace_id: current_trace_id(),
            },
        );
        let inputs = self.load_inputs(ctx, input).await?;
        self.loop_until_done(&mut run, &inputs).await
    }

    // the user pressed approve, so where do we pick up from? we dont replay the whole turn. we
    // run the one held call, add its result as if the model just asked for it, and drop back into
    // the same loop so it can finish the sentence.
    /// An approved action: run the held call, then loop.
    async fn resume_turn(
        &self,
        ctx: &RequestContext,
        pending: PendingAction,
    ) -> Result<Answer, AgentError> {
        let mut run = Run::new(ctx, "", Vec::new(), 0);
        run.reserve = self.reserve_for(ctx);
        let call = ToolCall {
            id: pending.call_id,
            name: pending.action.tool,
            arguments: pending.action.arguments,
        };
        let outcome = self.run_tool(ctx, 0, &call, run.gather_room()).await;
        let content = run.record_tool(&call.name, outcome);
        run.new_turns
            .push(Message::tool_result(&call.id, &call.name, content));

        let inputs = Inputs {
            history: self.load_history(ctx).await?,
            memory: Vec::new(),
            uploads: Vec::new(),
        };
        self.loop_until_done(&mut run, &inputs).await
    }

    // one pass of this loop = one model call plus whatever tools it asked for.
    /// Steps until the loop stops, then keeps the turns and builds the answer.
    async fn loop_until_done(
        &self,
        run: &mut Run<'_>,
        inputs: &Inputs,
    ) -> Result<Answer, AgentError> {
        loop {
            if let Some(status) = self.reached_limit(run) {
                return self.conclude(run, Stop::without_text(status)).await;
            }
            self.wrap_up(run);
            run.steps += 1;

            // notice the two different timeouts below. running out of gathering time is fine, we
            // still kept some time aside, so we go around once more and answer with what we have.
            // running out of all the time is the real deadline.
            let stop = match self.step(run, inputs).await {
                Ok(StepOutcome::Continue) => continue,
                Ok(StepOutcome::Stop(stop)) => stop,
                Err(ModelError::Cancelled) => Stop::without_text(RunStatus::Cancelled),
                Err(ModelError::Timeout) if run.can_still_answer() => {
                    tracing::info!(
                        steps = run.steps,
                        "gathering ran out of time; answering now"
                    );
                    run.force_answer = true;
                    continue;
                }
                Err(ModelError::Timeout) => Stop::without_text(RunStatus::Deadline),
                Err(error) => {
                    self.keep_failed_turn(run).await;
                    return Err(error.into());
                }
            };

            // the model thinks its done here. before we believe it there are two chances to send
            // it back: a tool failed and it never tried the sandbox, or it answered from its own
            // head when it should have looked it up. each happens at most once a turn, otherwise
            // we just built an infinite loop.
            if self.send_to_sandbox(run, &stop) || self.send_to_search(run, &stop).await {
                continue;
            }
            return self.conclude(run, stop).await;
        }
    }

    /// Keeps the turns of a request that failed, so the next message still knows the question.
    async fn keep_failed_turn(&self, run: &Run<'_>) {
        let stop = Stop::without_text(RunStatus::Error);
        if let Err(error) = self.conclude(run, stop).await {
            tracing::error!(%error, "turns of a failed request were not kept");
        }
    }
}
