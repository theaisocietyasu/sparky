//! The one message a turn lives in: steps while it runs, then the answer and its footers.

// all of discords limits meet in this file: 2000 characters per message, no real layout, and
// edits that replace everything. so the whole message gets rebuilt from the list of steps every
// time.

use std::fmt::Write;
use std::time::{Duration, Instant};

use crate::core::types::{ChatResponse, Progress};
use crate::render::reply::{MAX_MESSAGE, chunk};

/// Header of the message while a turn runs, after the spinner frame.
pub const THINKING: &str = "**Sparky is working on it…**";

/// Header of the message once the answer is being written.
pub const ANSWERING: &str = "**Sparky is answering…**";

/// Frames the header spinner cycles through, one per edit of the running card.
const SPINNER: [&str; 4] = ["\u{25d0}", "\u{25d3}", "\u{25d1}", "\u{25d2}"];

/// Prefix of one step line. The emoji the engine sends is the only marker a step carries.
const BULLET: &str = "-# ";

/// Items each footer keeps once footers are trimmed to fit.
const FOOTER_KEEP: usize = 3;

/// Longest label on a source button. Discord allows 80.
const LABEL_CHARS: usize = 40;

/// One step line and the key of the line it replaces, when it replaces one.
#[derive(Debug, Clone)]
struct Step {
    slot: Option<String>,
    text: String,
}

/// The steps the engine reported for one turn, in order, and the answer written so far.
#[derive(Debug, Default, Clone)]
pub struct Steps {
    lines: Vec<Step>,
    draft: Option<String>,
}

impl Steps {
    /// Applies one progress update and says whether what the card shows changed.
    pub fn apply(&mut self, progress: &Progress) -> bool {
        if progress.draft {
            return self.apply_draft(progress);
        }
        match (progress.clear, progress.slot.as_deref()) {
            (true, Some(slot)) => self.clear(slot),
            (_, slot) => self.push(slot, &progress.text),
        }
    }

    fn apply_draft(&mut self, progress: &Progress) -> bool {
        if progress.clear {
            return self.draft.take().is_some();
        }
        let text = progress.text.trim();
        if text.is_empty() || self.draft.as_deref() == Some(text) {
            return false;
        }
        self.draft = Some(text.to_owned());
        true
    }

    /// The answer written so far, when there is one.
    pub fn draft(&self) -> Option<&str> {
        self.draft.as_deref()
    }

    /// Records a step and says whether the list changed. A slot writes over the line of that slot.
    pub fn push(&mut self, slot: Option<&str>, text: &str) -> bool {
        let text = text.trim();
        if text.is_empty() {
            return false;
        }
        if let Some(key) = slot
            && let Some(held) = self
                .lines
                .iter_mut()
                .find(|line| line.slot.as_deref() == Some(key))
        {
            if held.text == text {
                return false;
            }
            text.clone_into(&mut held.text);
            return true;
        }
        if self.lines.last().is_some_and(|last| last.text == text) {
            return false;
        }
        self.lines.push(Step {
            slot: slot.map(str::to_owned),
            text: text.to_owned(),
        });
        true
    }

    /// Takes back the line of slot, and says whether one was there.
    pub fn clear(&mut self, slot: &str) -> bool {
        let before = self.lines.len();
        self.lines.retain(|line| line.slot.as_deref() != Some(slot));
        self.lines.len() != before
    }

    /// The steps so far, in order.
    pub fn lines(&self) -> Vec<String> {
        self.lines.iter().map(|line| line.text.clone()).collect()
    }
}

// remembers "something changed" and "when did we last paint", and says how long to wait. doesnt
// know anything about discord or async, so its easy to test.
/// Paces edits of the running card: at most one per interval.
#[derive(Debug, Clone)]
pub struct Pacer {
    every: Duration,
    last: Instant,
    dirty: bool,
}

impl Pacer {
    /// A pacer whose last edit happened at now.
    pub fn new(every: Duration, now: Instant) -> Self {
        Self {
            every,
            last: now,
            dirty: false,
        }
    }

    /// Records whether the card content changed.
    pub fn mark(&mut self, changed: bool) {
        self.dirty |= changed;
    }

    /// How long until the pending change is due, or None when nothing waits.
    pub fn wait(&self, now: Instant) -> Option<Duration> {
        self.dirty.then(|| {
            self.every
                .saturating_sub(now.saturating_duration_since(self.last))
        })
    }

    /// Records an edit made at now.
    pub fn flushed(&mut self, now: Instant) {
        self.dirty = false;
        self.last = now;
    }
}

// too long? hide the oldest step and try again, one by one, until it fits. what just happened is
// more interesting than how it started.
/// The message while the turn runs: steps, then answer so far. frame advances spinner per edit.
pub fn thinking(steps: &[String], draft: Option<&str>, limit: usize, frame: usize) -> String {
    let limit = clamp(limit);
    let draft = draft.map(str::trim).filter(|draft| !draft.is_empty());
    let title = if draft.is_some() { ANSWERING } else { THINKING };
    let header = format!("{} {title}", SPINNER[frame % SPINNER.len()]);
    let mut top = header.clone();
    for hidden in 0..=steps.len() {
        let mut out = header.clone();
        if hidden > 0 {
            let _ = write!(out, "\n-# {hidden} earlier {}", step_word(hidden));
        }
        for step in steps.iter().skip(hidden) {
            out.push('\n');
            out.push_str(&bullet(step));
        }
        let full = match draft {
            Some(text) => format!("{out}\n\n{text}"),
            None => out.clone(),
        };
        if full.len() <= limit {
            return full;
        }
        top = out;
    }
    let Some(text) = draft else {
        return fit(header, limit);
    };
    // Every step is folded and the draft still overflows. Keeps its newest part.
    let room = limit.saturating_sub(top.len() + "\n\n\u{2026}".len());
    format!("{top}\n\n\u{2026}{}", newest(text, room).trim_start())
}

/// The last bytes of text that fit in room, starting at a character boundary.
fn newest(text: &str, room: usize) -> &str {
    let mut start = text.len().saturating_sub(room);
    while !text.is_char_boundary(start) {
        start += 1;
    }
    &text[start..]
}

/// The finished turn: steps, answer, then the footers that have content.
pub fn answer(steps: &[String], response: &ChatResponse, limit: usize) -> Vec<String> {
    layout(0, steps, response, limit)
}

/// The card after an approval: old card's steps, a step for the decision, then the resumed answer.
pub fn resumed(old: &str, approved: bool, response: &ChatResponse, limit: usize) -> Vec<String> {
    let (folded, mut steps) = steps_of(old);
    steps.push(if approved { "approved" } else { "declined" }.to_owned());
    layout(folded, &steps, response, limit)
}

/// The turn that failed: steps, then the failure line.
pub fn failed(steps: &[String], line: &str, limit: usize) -> String {
    let limit = clamp(limit);
    let full = compose(&[&bullets(steps), line]);
    if full.len() <= limit {
        return full;
    }
    fit(compose(&[&count_line(steps.len()), line]), limit)
}

// after you press approve, the bot might have been restarted and forgot all the steps. but they
// are still in the message itself, so we read them back out of there. the message is our storage.
/// The steps a rendered card shows: how many were folded into a count, and the bullets.
pub fn steps_of(card: &str) -> (usize, Vec<String>) {
    let mut folded = 0;
    let mut steps = Vec::new();
    for line in card.lines() {
        let Some(rest) = line.strip_prefix(BULLET) else {
            continue;
        };
        // A folded step count shares the bullet prefix and is matched first.
        if let Some(count) = rest
            .strip_suffix(" steps")
            .or_else(|| rest.strip_suffix(" step"))
            .and_then(|count| count.parse::<usize>().ok())
        {
            folded += count;
        } else {
            steps.push(rest.to_owned());
        }
    }
    (folded, steps)
}

/// Lays out steps after folded earlier ones, the answer, and the footers, within limit.
fn layout(folded: usize, steps: &[String], response: &ChatResponse, limit: usize) -> Vec<String> {
    let limit = clamp(limit);
    let body = body(response);
    let shown = if folded > 0 {
        compose_lines(&count_line(folded), &bullets(steps))
    } else {
        bullets(steps)
    };
    let full = compose(&[&shown, &body, &footers(response, None)]);
    if full.len() <= limit {
        return vec![full];
    }
    let count = count_line(folded + steps.len());
    let collapsed = compose(&[&count, &body, &footers(response, None)]);
    if collapsed.len() <= limit {
        return vec![collapsed];
    }
    let trimmed = compose(&[&count, &body, &footers(response, Some(FOOTER_KEEP))]);
    chunk(&trimmed, limit)
}

/// One step as a small grey line.
fn bullet(step: &str) -> String {
    format!("{BULLET}{step}")
}

/// Every step as a line of its own.
fn bullets(steps: &[String]) -> String {
    steps
        .iter()
        .map(|step| bullet(step))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Folded steps as one subtext count. Empty for none.
fn count_line(count: usize) -> String {
    if count == 0 {
        String::new()
    } else {
        format!("-# {count} {}", step_word(count))
    }
}

/// The word for this many steps.
fn step_word(count: usize) -> &'static str {
    if count == 1 { "step" } else { "steps" }
}

/// The answer text, or what the status means when there is none, plus the approval line.
fn body(response: &ChatResponse) -> String {
    let text = response.text.trim();
    let Some(held) = &response.confirmation else {
        return if text.is_empty() {
            empty_answer(&response.status).to_owned()
        } else {
            text.to_owned()
        };
    };
    let approval = format!("**`{}` needs your approval:** {}", held.tool, held.summary);
    if text.is_empty() {
        approval
    } else {
        format!("{text}\n\n{approval}")
    }
}

/// What to say when a run ended without any text.
fn empty_answer(status: &str) -> &'static str {
    match status {
        "step_limit" => "I could not finish within the allowed number of steps.",
        "stalled" => "I kept repeating myself without getting further; try rephrasing.",
        "deadline" => "That took too long; please try again.",
        "cancelled" => "Cancelled.",
        _ => "I have no answer for that.",
    }
}

/// What sits under the answer: unlinked sources and memory the answer drew on. keep caps each list.
fn footers(response: &ChatResponse, keep: Option<usize>) -> String {
    compose_lines(
        &sources_footer(response, keep),
        &memories_footer(&response.memories, keep),
    )
}

/// The sources without a link of their own, or nothing. The linked ones are buttons.
fn sources_footer(response: &ChatResponse, keep: Option<usize>) -> String {
    let unlinked: Vec<&str> = response
        .citations
        .iter()
        .filter(|citation| citation.url.as_deref().unwrap_or("").trim().is_empty())
        .map(|citation| citation.title.as_str())
        .collect();
    if unlinked.is_empty() {
        return String::new();
    }
    let shown = kept(&unlinked, keep).join(", ");
    // The subtext prefix is reserved for step lines read back out of the card.
    let mut line = format!("**\u{1f4da} Also from** {shown}");
    if let Some(count) = hidden(unlinked.len(), keep) {
        let _ = write!(line, ", and {count} more");
    }
    line
}

/// The memories the answer drew on, one per line, or nothing.
fn memories_footer(memories: &[String], keep: Option<usize>) -> String {
    if memories.is_empty() {
        return String::new();
    }
    let mut list = String::from("**\u{1f9e0} Memory used**");
    for memory in kept(memories, keep) {
        let _ = write!(list, "\n- {memory}");
    }
    if let Some(count) = hidden(memories.len(), keep) {
        let _ = write!(list, "\nand {count} more");
    }
    list
}

/// The label a source button carries: its title, held to what Discord shows.
pub fn source_label(title: &str) -> String {
    let title = title.replace('_', " ");
    let title = title.trim();
    if title.chars().count() <= LABEL_CHARS {
        return title.to_owned();
    }
    let kept: String = title.chars().take(LABEL_CHARS - 1).collect();
    format!("{}\u{2026}", kept.trim_end())
}

/// The first keep items, or all of them.
fn kept<T>(items: &[T], keep: Option<usize>) -> &[T] {
    keep.and_then(|keep| items.get(..keep)).unwrap_or(items)
}

/// How many items keep leaves out, if any.
fn hidden(total: usize, keep: Option<usize>) -> Option<usize> {
    keep.map(|keep| total.saturating_sub(keep))
        .filter(|&count| count > 0)
}

/// Non-empty parts separated by a blank line.
fn compose(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// Two non-empty parts on consecutive lines.
fn compose_lines(first: &str, second: &str) -> String {
    [first, second]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The first sendable piece of text.
fn fit(text: String, limit: usize) -> String {
    if text.len() <= limit {
        return text;
    }
    chunk(&text, limit).into_iter().next().unwrap_or_default()
}

/// A configured limit held to what Discord accepts.
fn clamp(limit: usize) -> usize {
    limit.clamp(1, MAX_MESSAGE)
}
