//! The nudges that need no search: worked out from deadlines and memories alone.

// all the "should we say something" logic, and not one model call in here. facts go in, actions
// come out, no db and no clock. thats why its so easy to test: you just make up a monday morning.
//
// every nudge has a key, like due:<this assignment>. once a key was sent its never sent again.
// thats the whole trick behind not repeating yourself.
//
// facts      what we know about one student right now
// settings   the hours, days and words an admin can change
// keys       the keys, wording is how things are said
// deadlines  the rules about one item: due soon, new, start early, how did it go
// weekly     the rules about a whole day or week: brief, plan, exam week, wins
// student    the rules about the student: a plan they mentioned, the first tips

pub mod deadlines;
mod facts;
pub mod keys;
mod settings;
mod student;
mod weekly;
mod wording;

pub use deadlines::{after_due, due_soon, new_items, start_early};
pub use facts::{Facts, SourcedItem, is_work};
pub use keys::{day_key, week_key};
pub use settings::Rules;
pub use student::{follow_up, tips};
pub use weekly::{brief, exam_week, is_exam_week, week_plan, wins};
pub use wording::when;

use crate::core::types::nudge::{Nudge, NudgeKind};

/// Local hour after which most nudges wait for the next day.
pub const DAY_ENDS: u32 = 20;
/// Local hour after which the nudges about work wait too.
pub const EVENING_ENDS: u32 = 21;

/// What a rule wants done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Send this nudge.
    Send(Nudge),
    /// Mark these keys sent without saying anything.
    Mark(NudgeKind, Vec<String>),
}

impl Action {
    /// Sends one nudge under these keys.
    fn send(kind: NudgeKind, keys: Vec<String>, text: String) -> Self {
        Self::Send(Nudge { kind, keys, text })
    }
}

/// Every rule in the order nudges are worth sending: the most urgent first.
pub fn all(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let mut actions = Vec::new();
    actions.extend(due_soon(facts, rules));
    actions.extend(new_items(facts, rules));
    actions.extend(exam_week(facts, rules));
    actions.extend(start_early(facts, rules));
    actions.extend(after_due(facts, rules));
    actions.extend(follow_up(facts, rules));
    actions.extend(brief(facts, rules));
    actions.extend(week_plan(facts, rules));
    actions.extend(wins(facts, rules));
    actions.extend(tips(facts, rules));
    actions
}

/// Every key the rules may ask about, so the store is asked once.
pub fn candidate_keys(facts: &Facts<'_>, rules: &Rules) -> Vec<String> {
    let mut candidates = deadlines::candidate_keys(facts);
    candidates.extend(weekly::candidate_keys(facts));
    candidates.extend(student::candidate_keys(facts, rules));
    candidates
}
