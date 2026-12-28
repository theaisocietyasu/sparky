//! Detailed progress: one line per event with the tool names, the arguments and the results.

use serde_json::Value;

use super::TraceEvent;
use super::progress::ProgressStyle;
use crate::core::text::{cut_front, cut_to_fit, one_line, plural};
use crate::core::types::safety::policy::Decision;
use crate::core::types::tools::SEARCH;

impl TraceEvent {
    /// A line for someone who wants to see what the agent does, or None when it is bookkeeping.
    pub fn detailed(&self, style: ProgressStyle) -> Option<String> {
        let detail = style.detail_chars;
        match self {
            Self::ModelStarted { .. } => Some("\u{1f914} thinking".to_owned()),
            Self::ModelReasoning { text, .. } => {
                let so_far = cut_front(&one_line(text), style.thought_chars);
                (!so_far.is_empty()).then(|| format!("\u{1f914} {so_far}"))
            }
            Self::ModelThought { text, .. } => {
                let thought = cut_to_fit(&one_line(text), style.thought_chars);
                (!thought.is_empty()).then(|| format!("\u{1f4ad} {thought}"))
            }
            Self::ToolStarted {
                tool, arguments, ..
            } => {
                let call = call_line(tool, arguments, detail);
                Some(format!("\u{1f527} {call} \u{2014} {}", doing(tool)))
            }
            Self::ToolCall {
                tool,
                arguments,
                result,
                ..
            } => {
                let call = call_line(tool, arguments, detail);
                Some(result_line(&call, result, detail))
            }
            Self::MemoryRecalled { count: 0 } => None,
            Self::MemoryRecalled { count } => Some(format!(
                "\u{1f9e0} remembering {count} {} about you",
                plural(*count, "thing", "things")
            )),
            Self::MemoryWritten { .. } => Some("\u{1f4dd} remembering that".to_owned()),
            Self::MemoryForgotten => Some("\u{1f5d1} forgetting that".to_owned()),
            Self::GuardrailBlocked { stage, .. } => {
                Some(format!("\u{1f6d1} the {} was not allowed", stage.as_str()))
            }
            Self::Compaction { turns } => Some(format!(
                "\u{1f5dc}\u{fe0f} summarising {turns} earlier messages"
            )),
            Self::FileAttached { name, error, .. } => Some(match error {
                None => format!("\u{1f4ce} opened `{name}`"),
                Some(_) => format!("\u{1f4ce} could not open `{name}`"),
            }),
            Self::PolicyDecision { tool, decision, .. } => match decision {
                Decision::Deny { .. } => Some(format!("\u{1f6ab} `{tool}` was not allowed")),
                Decision::Confirm(_) => Some(format!("\u{270b} `{tool}` needs your approval")),
                Decision::Allow => None,
            },
            Self::ModelError { retried: true, .. } => {
                Some("\u{1f504} the model stumbled, retrying".to_owned())
            }
            Self::GuardrailRedacted { .. }
            | Self::ToolResultStored { .. }
            | Self::RequestStarted { .. }
            | Self::ContextAssembled { .. }
            | Self::ModelCall { .. }
            | Self::ModelAnswered { .. }
            | Self::AnswerDraft { .. }
            | Self::AnswerDraftCleared { .. }
            | Self::ModelError { .. }
            | Self::Completed { .. } => None,
        }
    }
}

/// A tool with the arguments it was called with, these held to limit characters.
fn call_line(tool: &str, arguments: &Value, limit: usize) -> String {
    let mut shown = Vec::new();
    for (key, value) in arguments.as_object().into_iter().flatten() {
        // a text prints without its quotes, everything else as the json it is.
        match value {
            Value::String(text) => shown.push(format!("{key}: {text}")),
            other => shown.push(format!("{key}: {other}")),
        }
    }
    if shown.is_empty() {
        return format!("`{tool}`");
    }
    let shown = cut_to_fit(&one_line(&shown.join(", ")), limit);
    format!("`{tool}` ({shown})")
}

/// How a call ended: what came back, or why it failed.
fn result_line(call: &str, result: &Result<String, String>, limit: usize) -> String {
    match result {
        Ok(output) => {
            let shown = cut_to_fit(&one_line(output), limit);
            if shown.is_empty() {
                format!("\u{2705} {call} \u{2014} nothing came back")
            } else {
                format!("\u{2705} {call} \u{2192} {shown}")
            }
        }
        Err(error) => {
            let shown = cut_to_fit(&one_line(error), limit);
            format!("\u{274c} {call} \u{2014} {shown}")
        }
    }
}

/// What a tool is shown as while it runs.
fn doing(tool: &str) -> &'static str {
    if tool == SEARCH {
        "searching"
    } else {
        "running"
    }
}
