//! One loop step: assemble the prompt, call the model, check the response, run what it asked.

// one step reads top to bottom like this:
// build the prompt -> call the model -> is the reply allowed? -> no tool calls means its the
// answer -> otherwise ask the policy about each call -> run them

use super::Agent;
use super::authorize::HeldError;
use super::conclude::Stop;
use super::guard::Guarded;
use super::prompt::assemble::assemble;
use super::run::{Inputs, Run};
use crate::core::types::agent::assemble::{Sections, Templates};
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::Message;
use crate::core::types::model::{FinishReason, ModelError, ModelResponse};
use crate::core::types::safety::guardrail::Stage;
use crate::core::types::safety::policy::ConfirmationRequest;
use crate::core::types::safety::redact::truncate;
use crate::core::types::tools::{REMEMBER, SEARCH};
use crate::core::types::trace::{RunStatus, TraceEvent};

/// What a step decided.
pub(super) enum StepOutcome {
    /// Keep looping.
    Continue,
    /// Stop here.
    Stop(Stop),
}

impl Agent {
    /// One model call and whatever tool calls it asks for.
    pub(super) async fn step(
        &self,
        run: &mut Run<'_>,
        inputs: &Inputs,
    ) -> Result<StepOutcome, ModelError> {
        let ctx = run.ctx;
        let messages = self.build_prompt(run, inputs);
        let thinking = self.decide_thinking(run);
        self.deps
            .trace
            .emit(ctx, TraceEvent::ModelStarted { step: run.steps });
        let (response, thought) = self.answer_with_thinking(run, &messages, thinking).await?;
        run.new_turns.push(response.as_message());
        let thought_shown = self.report_thought(ctx, run.steps, thought, &response);

        let asked_for_tools = !response.tool_calls.is_empty();
        let stage = if asked_for_tools {
            Stage::Capability
        } else {
            Stage::Answer
        };
        let text = match self.guard(ctx, run.steps, stage, &response.content).await {
            Guarded::Text(text) => text,
            Guarded::Blocked(stop) => return Ok(StepOutcome::Stop(stop)),
        };

        if !asked_for_tools {
            // A step that showed a thought keeps it in place of the answered line.
            if !thought_shown {
                self.deps
                    .trace
                    .emit(ctx, TraceEvent::ModelAnswered { step: run.steps });
            }
            return Ok(StepOutcome::Stop(answer(&response, text, run.force_answer)));
        }
        // A step offered no tools that still asks for some answers with its text instead.
        if run.force_answer {
            return Ok(StepOutcome::Stop(answer(&response, text, true)));
        }

        match self.authorize_all(run, &response.tool_calls).await {
            Ok(allowed) => Ok(self.execute(run, allowed).await),
            Err(HeldError::Confirm(request)) => {
                Ok(StepOutcome::Stop(wait_for_confirmation(request)))
            }
            Err(HeldError::Store(error)) => Err(ModelError::Transport(format!(
                "could not hold the action for approval: {error}"
            ))),
        }
    }

    // easy to forget: the tool schemas are sent with every single call and they eat the same
    // context window as the chat. so we subtract them first and give the prompt whats left.
    /// Assembles the next prompt within the budget left after tool schemas, and records what fit.
    fn build_prompt(&self, run: &mut Run<'_>, inputs: &Inputs) -> Vec<Message> {
        let mut budget = self.config.budget;
        let tool_tokens = self.deps.tools.estimated_tokens(budget.chars_per_token);
        budget.total = budget.total.saturating_sub(tool_tokens);

        let sections = Sections {
            system: &self.instructions(),
            memory: &inputs.memory,
            uploads: &inputs.uploads,
            history: &inputs.history,
            turn: run.turns_after_input(),
            capabilities: &self.capabilities(run.ctx.visibility),
            input: run.input,
            date: &self.prompt.today(),
            templates: self.offered_templates(),
        };
        let assembled = assemble(run.ctx, &sections, budget);

        run.memories_in_prompt = inputs
            .memory
            .iter()
            .take(assembled.memory_used)
            .map(|memory| memory.content.clone())
            .collect();
        self.deps.trace.emit(
            run.ctx,
            TraceEvent::ContextAssembled {
                step: run.steps,
                message_count: assembled.messages.len(),
                estimated_tokens: assembled.estimated_tokens + tool_tokens,
            },
        );
        let mut messages = assembled.messages;
        if run.force_answer {
            messages.push(Message::system(self.prompt.answer_only_line.clone()));
        }
        messages
    }

    // why blank some of them? if we explain rules for a tool the model cant see, it will try to
    // call it anyway.
    /// The prompt wording, without the rules of tools that are not offered.
    fn offered_templates(&self) -> Templates<'_> {
        let mut templates = self.prompt.templates();
        if self.deps.tools.get(REMEMBER).is_none() {
            templates.memory_rules = "";
            templates.onboarding_rules = "";
        }
        if self.deps.tools.get(SEARCH).is_none() {
            templates.discovery_rules = "";
        }
        templates
    }

    /// Reports what the model was thinking on this step, and says whether anything was shown.
    fn report_thought(
        &self,
        ctx: &RequestContext,
        step: u32,
        thought: Option<String>,
        response: &ModelResponse,
    ) -> bool {
        // no thought, but it wrote "let me check that" before calling a tool? thats as good.
        let preamble = response.content.trim();
        let has_preamble = !response.tool_calls.is_empty() && !preamble.is_empty();
        let shown = thought.or_else(|| has_preamble.then(|| preamble.to_owned()));
        let Some(text) = shown else {
            return false;
        };
        self.deps.trace.emit(
            ctx,
            TraceEvent::ModelThought {
                step,
                text: truncate(&text, self.config.max_span_value_chars),
            },
        );
        true
    }
}

// so the model stopped asking for tools, but did it actually say anything? sometimes it comes
// back empty, and an empty discord message is the worst answer of all. so we work out why it was
// empty and say that instead.
/// How a step that asked for no tools ends the run.
fn answer(response: &ModelResponse, text: String, force_answer: bool) -> Stop {
    let wrote_a_call = force_answer && is_call_text(&text);
    if !text.trim().is_empty() && !wrote_a_call {
        return Stop::new(RunStatus::Answered, text);
    }
    if force_answer {
        return Stop::new(
            RunStatus::Stalled,
            "I could not turn what I found into an answer. Try rephrasing.",
        );
    }
    let ran_out_of_room = response.finish_reason == FinishReason::Length;
    let only_thought = !response.reasoning.trim().is_empty();
    if ran_out_of_room || only_thought {
        return Stop::new(
            RunStatus::Answered,
            "I ran out of room before finishing the answer.",
        );
    }
    Stop::new(
        RunStatus::Answered,
        "The model returned nothing. Try rephrasing.",
    )
}

// we took the tools away and told it to answer, and sometimes it still writes the tool call, just
// as plain json text. thats not an answer, dont show it to a student.
/// Whether text is a tool call written out as JSON rather than an answer.
fn is_call_text(text: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(text.trim())
        .is_ok_and(|value| value.get("name").is_some() && value.get("arguments").is_some())
}

/// The stop of a step whose action the caller must approve first.
fn wait_for_confirmation(request: ConfirmationRequest) -> Stop {
    Stop {
        status: RunStatus::AwaitingConfirmation,
        text: format!("Before I do that, please confirm: {}", request.summary),
        confirmation: Some(request),
    }
}
