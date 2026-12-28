//! Whether one model call of the loop thinks.

// should the model think before this call? thinking gives better plans but it is slow, and most
// messages are "when does the library close".
//
// so auto mode just goes down a list and the first match wins. order matters a lot here: "answer
// now" beats everything, then "the last tool failed" (thats when thinking really helps), then the
// words in the question, then its length.

use crate::core::types::agent::thinking::{
    ThinkingChoice, ThinkingMode, ThinkingReason, ThinkingRules, words,
};

/// What the loop knows about a step before it calls the model.
#[derive(Debug, Clone, Copy)]
pub struct StepSignals<'a> {
    /// The call is offered no tools.
    pub answer_only: bool,
    /// The turns of this request hold a tool result.
    pub tool_results: bool,
    /// The latest tool call failed or returned nothing.
    pub tool_failed: bool,
    /// The question of this request. Empty when resuming after an approval.
    pub input: &'a str,
}

/// Decides thinking for one call. The first rule that applies wins.
pub fn decide(rules: &ThinkingRules, step: &StepSignals<'_>) -> ThinkingChoice {
    let choose = |on, reason| ThinkingChoice { on, reason };
    match rules.mode {
        ThinkingMode::On => return choose(true, ThinkingReason::Mode),
        ThinkingMode::Off => return choose(false, ThinkingReason::Mode),
        ThinkingMode::Auto => {}
    }
    if step.answer_only {
        choose(false, ThinkingReason::AnswerOnly)
    } else if rules.recover && step.tool_failed {
        choose(true, ThinkingReason::Recover)
    } else if has_cue(step.input, &rules.cues) {
        choose(true, ThinkingReason::Cue)
    } else if step.input.chars().count() > rules.max_quick_chars {
        choose(true, ThinkingReason::Long)
    } else if step.tool_results {
        choose(rules.after_tools, ThinkingReason::AfterTools)
    } else if rules.plan_searches {
        choose(true, ThinkingReason::Plan)
    } else {
        choose(false, ThinkingReason::Quick)
    }
}

// compare whole words, not letters. "plan" should not match "planet".
/// Whether input holds any cue as whole words, ignoring case.
fn has_cue(input: &str, cues: &[String]) -> bool {
    let asked = words(input);
    cues.iter().any(|cue| {
        let cue = words(cue);
        !cue.is_empty()
            && asked
                .windows(cue.len())
                .any(|window| window == cue.as_slice())
    })
}
