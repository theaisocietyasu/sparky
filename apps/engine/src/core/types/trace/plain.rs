//! Plain progress: short everyday phrases for a student, with no tool names, arguments or results.

// nobody cares that we called canvas_deadlines({"days": 7}). they care that sparky is checking
// their canvas. so every tool gets a normal sentence here, and new ones fall back to their name
// without the underscores.

use serde_json::Value;

use super::TraceEvent;
use crate::core::text::{cut_to_fit, one_line};
use crate::core::types::safety::policy::Decision;
use crate::core::types::tools::SEARCH;

/// Characters of a search query a plain line quotes.
const QUERY_CHARS: usize = 48;

/// What every tool is called in a plain line: its name, while it runs, once it has run, and what
/// could not be reached when it fails.
const TOOL_WORDS: &[(&str, &str, &str, &str)] = &[
    (
        "canvas_deadlines",
        "Checking your Canvas",
        "Checked your Canvas",
        "Canvas",
    ),
    (
        "upcoming",
        "Checking what is coming up",
        "Checked what is coming up",
        "your schedule",
    ),
    (
        "search_papers",
        "Searching research papers",
        "Searched research papers",
        "the paper search",
    ),
    (
        "search_chats",
        "Looking back at your chats",
        "Looked back at your chats",
        "your chats",
    ),
    (
        "calculate",
        "Working it out",
        "Worked it out",
        "the calculator",
    ),
    ("read_page", "Reading the page", "Read the page", "the page"),
    (
        "wikipedia_lookup",
        "Looking it up on Wikipedia",
        "Looked it up on Wikipedia",
        "Wikipedia",
    ),
    ("remember", "Saving that", "Saved that", "your memories"),
    (
        "forget_memory",
        "Forgetting that",
        "Forgot that",
        "your memories",
    ),
    (
        "remind",
        "Setting a reminder",
        "Set a reminder",
        "reminders",
    ),
    (
        "cancel_reminder",
        "Cancelling a reminder",
        "Cancelled a reminder",
        "reminders",
    ),
    (
        "run_sandbox",
        "Working it out",
        "Worked it out",
        "the workspace",
    ),
];

/// What the live sources are called in a plain line, by the source argument of a search.
const SOURCE_WORDS: &[(&str, &str)] = &[
    ("", "ASU pages"),
    ("courses", "the class search"),
    ("library", "library hours"),
    ("library_hours", "library hours"),
    ("events", "campus events"),
    ("shuttles", "shuttle times"),
    ("web", "the web"),
];

/// What a tool does, as a line while it runs and a line once it has run.
struct Action {
    running: String,
    done: String,
    place: String,
}

impl TraceEvent {
    /// A plain line for a student, or None when the event says nothing a student needs.
    pub fn plain(&self) -> Option<String> {
        match self {
            Self::ModelStarted { .. } => Some("\u{1f914} Thinking".to_owned()),
            Self::ToolStarted {
                tool, arguments, ..
            } => {
                let action = action_of(tool, arguments);
                Some(format!("\u{1f527} {}", action.running))
            }
            Self::ToolCall {
                tool,
                arguments,
                result,
                ..
            } => {
                let action = action_of(tool, arguments);
                Some(match result {
                    Ok(_) => format!("\u{2705} {}", action.done),
                    Err(_) => format!("\u{274c} Could not reach {}", action.place),
                })
            }
            Self::MemoryWritten { .. } => Some("\u{1f4dd} Noted for later".to_owned()),
            Self::MemoryForgotten => Some("\u{1f5d1} Forgot that".to_owned()),
            Self::GuardrailBlocked { .. } => Some("\u{1f6d1} That was not allowed".to_owned()),
            Self::FileAttached { name, error, .. } => Some(match error {
                None => format!("\u{1f4ce} Read {name}"),
                Some(_) => format!("\u{1f4ce} Could not open {name}"),
            }),
            Self::PolicyDecision { decision, .. } => match decision {
                Decision::Deny { .. } => Some("\u{1f6ab} That is not allowed here".to_owned()),
                Decision::Confirm(_) => Some("\u{270b} Waiting for your OK".to_owned()),
                Decision::Allow => None,
            },
            Self::ModelError { retried: true, .. } => Some("\u{1f504} Trying again".to_owned()),
            _ => None,
        }
    }
}

/// The words a tool is shown with.
fn action_of(tool: &str, arguments: &Value) -> Action {
    if tool == SEARCH {
        return search_action(arguments);
    }
    let known = TOOL_WORDS.iter().find(|(name, ..)| *name == tool);
    if let Some((_, running, done, place)) = known {
        return Action {
            running: (*running).to_owned(),
            done: (*done).to_owned(),
            place: (*place).to_owned(),
        };
    }
    let words = tool
        .trim_start_matches("platform_")
        .replace(['_', '.'], " ");
    Action {
        running: format!("Using {words}"),
        done: format!("Used {words}"),
        place: words,
    }
}

/// A search says what it looks for, or where when it reads one live source.
fn search_action(arguments: &Value) -> Action {
    let query = text_argument(arguments, "query").map(quoted);
    let source = text_argument(arguments, "source").unwrap_or_default();
    let place = source_words(source);
    let running = match (query, source) {
        (Some(query), "") => format!("Looking up {query}"),
        (Some(query), "web") => format!("Searching the web for {query}"),
        _ => format!("Checking {place}"),
    };
    Action {
        running,
        done: format!("Checked {place}"),
        place,
    }
}

/// What a live source is called in a plain line. An unknown one is its name without underscores.
fn source_words(source: &str) -> String {
    let known = SOURCE_WORDS.iter().find(|(name, _)| *name == source);
    match known {
        Some((_, words)) => (*words).to_owned(),
        None => source.replace('_', " "),
    }
}

/// A string argument of a call, trimmed, or None when it is missing or empty.
fn text_argument<'a>(arguments: &'a Value, key: &str) -> Option<&'a str> {
    let text = arguments.get(key)?.as_str()?.trim();
    (!text.is_empty()).then_some(text)
}

/// A query in curly quotes, held to a short length.
fn quoted(query: &str) -> String {
    let shown = cut_to_fit(&one_line(query), QUERY_CHARS);
    format!("\u{201c}{shown}\u{201d}")
}
