//! Per-request state the loop carries: what loaded before the first call, what steps accumulate.

// Inputs is what we knew before the first model call and it doesnt change. Run is the scratchpad,
// every step writes on it. keeping them apart makes it obvious what a step is allowed to touch.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::Message;
use crate::core::types::knowledge::evidence::Citation;
use crate::core::types::memory::Memory;
use crate::core::types::model::Usage;
use crate::core::types::tools::{ToolError, ToolRun};

/// What one request loaded before its first model call.
pub(super) struct Inputs {
    pub(super) history: Vec<Message>,
    pub(super) memory: Vec<Memory>,
    /// One prompt line per file the user attached.
    pub(super) uploads: Vec<String>,
}

/// What one tool call gave back.
pub(super) struct ToolOutcome {
    pub(super) result: Result<String, ToolError>,
    /// Pages the tool read, for the source chips.
    pub(super) sources: Vec<Citation>,
}

/// Mutable state carried across steps.
pub(super) struct Run<'a> {
    pub(super) ctx: &'a RequestContext,
    pub(super) input: &'a str,
    pub(super) started: Instant,
    pub(super) steps: u32,
    pub(super) usage: Usage,
    /// Turns produced during this request, persisted at the end. First is the user input.
    pub(super) new_turns: Vec<Message>,
    // small models love asking the same thing twice, so we remember every call we already made.
    /// Every tool and arguments pair already executed this request.
    pub(super) seen_calls: HashSet<String>,
    /// Tools that ran, in order, for the answer and the client.
    pub(super) tool_runs: Vec<ToolRun>,
    /// Content of the memories that fit the prompt on the most recent step.
    pub(super) memories_in_prompt: Vec<String>,
    /// Pages the tools read, in the order they read them.
    pub(super) tool_sources: Vec<Citation>,
    /// Set after a step of nothing but repeats. The next model call gets no tools.
    pub(super) force_answer: bool,
    /// Set once the run has been sent back to try the sandbox. It is offered once a turn.
    pub(super) sent_to_sandbox: bool,
    /// Set once an answer written without tools has gone to the grounding check. It runs once a turn.
    pub(super) sent_to_search: bool,
    /// Leading new_turns entries that assembly appends itself, which the prompt must not repeat.
    pub(super) appended_by_assembly: usize,
    /// Time kept for the final answer. Gathering stops when less is left.
    pub(super) reserve: Duration,
}

impl<'a> Run<'a> {
    /// Fresh state for one request; new_turns holds the turns known before the first step.
    pub(super) fn new(
        ctx: &'a RequestContext,
        input: &'a str,
        new_turns: Vec<Message>,
        appended_by_assembly: usize,
    ) -> Self {
        Self {
            ctx,
            input,
            started: Instant::now(),
            steps: 0,
            usage: Usage::default(),
            new_turns,
            seen_calls: HashSet::new(),
            tool_runs: Vec::new(),
            memories_in_prompt: Vec::new(),
            tool_sources: Vec::new(),
            force_answer: false,
            sent_to_sandbox: false,
            sent_to_search: false,
            appended_by_assembly,
            reserve: Duration::ZERO,
        }
    }

    // the model never sees a rust error. a failed tool just reads as "error: why it failed", and
    // it can try something else.
    /// Notes that a tool ran and what it read, and returns the text the model gets back.
    pub(super) fn record_tool(&mut self, tool: &str, outcome: ToolOutcome) -> String {
        self.cite(outcome.sources);
        self.tool_runs.push(ToolRun {
            tool: tool.to_owned(),
            ok: outcome.result.is_ok(),
        });
        outcome
            .result
            .unwrap_or_else(|error| format!("error: {error}"))
    }

    /// Adds the sources a tool read, skipping any that would show as the same chip.
    fn cite(&mut self, sources: Vec<Citation>) {
        for citation in sources {
            // two different urls can still look like the same chip to a student (same title, same
            // site), so we compare what they would see and not only the url.
            let shown =
                |citation: &Citation| (citation.title.clone(), host(citation.url.as_deref()));
            let duplicate = self.tool_sources.iter().any(|kept| {
                (kept.url.is_some() && kept.url == citation.url) || shown(kept) == shown(&citation)
            });
            if !duplicate {
                self.tool_sources.push(citation);
            }
        }
    }

    /// Time left for gathering before the answer reserve. All of what is left once that runs out.
    pub(super) fn gather_room(&self) -> Duration {
        let left = self.ctx.remaining();
        let room = left.saturating_sub(self.reserve);
        // why not just return zero? because once the reserve is all thats left, the next call is
        // the answer itself and it should get everything.
        if room.is_zero() { left } else { room }
    }

    /// Whether a run that ran out of gathering time has time left for one answer.
    pub(super) fn can_still_answer(&self) -> bool {
        !self.force_answer && !self.ctx.remaining().is_zero()
    }

    /// The turns of this request after the input, which prompt assembly appends itself.
    pub(super) fn turns_after_input(&self) -> &[Message] {
        self.new_turns
            .get(self.appended_by_assembly..)
            .unwrap_or_default()
    }
}

/// Milliseconds since started.
pub(super) fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

/// The host of a URL without its www prefix, as a source chip shows it.
fn host(url: Option<&str>) -> Option<String> {
    let url = url?;
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    Some(host.trim_start_matches("www.").to_ascii_lowercase())
}
