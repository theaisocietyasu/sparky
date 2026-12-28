//! The rules about one item: due soon, new on Canvas, start early, how did it go.

use chrono::Duration;

use super::facts::{Facts, is_work};
use super::keys::{baseline_key, item_key};
use super::settings::Rules;
use super::wording::{MAX_LISTED, item_line, pick_line, when};
use super::{Action, EVENING_ENDS};
use crate::core::types::nudge::NudgeKind;
use crate::core::types::tools::REMIND;
use crate::core::types::tools::upcoming::UpcomingItem;

/// Tool of the Canvas upcoming source; only its items count as new assignments.
pub const CANVAS_TOOL: &str = "canvas_deadlines";

/// The keys these rules may ask about.
pub(super) fn candidate_keys(facts: &Facts<'_>) -> Vec<String> {
    let mut keys = vec![baseline_key(CANVAS_TOOL)];
    for (tool, item) in facts.items {
        keys.push(item_key("due", tool, item));
        keys.push(item_key("early", tool, item));
        keys.push(item_key("after", tool, item));
        if *tool == CANVAS_TOOL {
            keys.push(item_key("new", tool, item));
        }
    }
    keys
}

/// A nudge for each item due within due_soon_hours.
pub fn due_soon(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let mut actions = Vec::new();
    for (tool, item) in facts.within(rules.due_soon_hours) {
        let key = item_key("due", tool, item);
        // A reminder fires on its own, so it gets no second nudge.
        if *tool == REMIND || facts.was_sent(&key) {
            continue;
        }
        let due = when(item, facts.now, facts.offset);
        let text = format!("Heads up: {} is due {due}.", item.title);
        actions.push(Action::send(NudgeKind::DueSoon, vec![key], text));
    }
    actions
}

// the first time we read somebodys canvas, everything is "new", like 40 assignments at once. so
// the first sync sends nothing, it only remembers what was there. from then on new really means
// new.
/// One nudge listing Canvas items that were not there before. The first look only remembers them.
pub fn new_items(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let new_key = |item: &UpcomingItem| item_key("new", CANVAS_TOOL, item);
    let on_canvas = facts
        .within(rules.new_item_days * 24)
        .filter(|(tool, _)| *tool == CANVAS_TOOL)
        .map(|(_, item)| item);

    let baseline = baseline_key(CANVAS_TOOL);
    if !facts.was_sent(&baseline) {
        let mut keys: Vec<String> = on_canvas.map(new_key).collect();
        keys.push(baseline);
        return vec![Action::Mark(NudgeKind::NewItem, keys)];
    }
    let fresh: Vec<&UpcomingItem> = on_canvas
        .filter(|item| !facts.was_sent(&new_key(item)))
        .collect();
    if fresh.is_empty() {
        return Vec::new();
    }
    let lines: Vec<String> = fresh
        .iter()
        .take(MAX_LISTED)
        .map(|item| item_line(item, facts))
        .collect();
    let text = match lines.as_slice() {
        [one] => format!("New on Canvas: {one}."),
        many => format!("New on Canvas:\n- {}", many.join("\n- ")),
    };
    let keys = fresh.into_iter().map(new_key).collect();
    vec![Action::send(NudgeKind::NewItem, keys, text)]
}

/// A nudge for a big assignment or exam start_early_days out, in the daytime.
pub fn start_early(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    if !facts.hour_in(9..EVENING_ENDS) {
        return Vec::new();
    }
    let from = facts.now + Duration::days(rules.start_early_days - 1);
    let until = facts.now + Duration::days(rules.start_early_days);
    for (tool, item) in facts.between(from, until) {
        let key = item_key("early", tool, item);
        if !is_big_work(tool, item, rules) || facts.was_sent(&key) {
            continue;
        }
        let due = when(item, facts.now, facts.offset);
        let text = format!(
            "{} is due {due}. Starting it today makes the week a lot easier. Want me to set a \
             reminder to work on it?",
            item.title
        );
        return vec![Action::send(NudgeKind::StartEarly, vec![key], text)];
    }
    Vec::new()
}

// we cant see in canvas if you handed it in, the calendar feed only has dates. so we ask "how did
// it go" and never claim that you missed it.
/// A check in on one big item a few hours after it was due, in the daytime.
pub fn after_due(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    if !facts.hour_in(10..EVENING_ENDS) {
        return Vec::new();
    }
    let from = facts.now - Duration::hours(rules.after_due_hours);
    let until = facts.now - Duration::hours(1);
    for (tool, item) in facts.between(from, until) {
        let key = item_key("after", tool, item);
        if !is_big_work(tool, item, rules) || facts.was_sent(&key) {
            continue;
        }
        let Some(line) = pick_line(&rules.after_due_lines, &key) else {
            return Vec::new();
        };
        let text = line.replace("{title}", &item.title);
        return vec![Action::send(NudgeKind::AfterDue, vec![key], text)];
    }
    Vec::new()
}

/// Whether an item is the student's own work and its title names something big.
fn is_big_work(tool: &str, item: &UpcomingItem, rules: &Rules) -> bool {
    is_work(tool) && names_any(&item.title, &rules.big_work)
}

/// Whether a title holds one of words, alone or in the plural.
pub(super) fn names_any(title: &str, words: &[String]) -> bool {
    title
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .any(|part| {
            words
                .iter()
                .any(|word| part == word || part == format!("{word}s"))
        })
}
