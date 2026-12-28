//! The rules about the student: a plan they mentioned, and the tips of their first days.

use chrono::Duration;

use super::facts::Facts;
use super::keys::{day_key, follow_key, tip_key};
use super::settings::Rules;
use super::{Action, DAY_ENDS};
use crate::core::types::memory::{Memory, MemoryKind};
use crate::core::types::nudge::NudgeKind;

/// The keys these rules may ask about.
pub(super) fn candidate_keys(facts: &Facts<'_>, rules: &Rules) -> Vec<String> {
    let mut keys = vec![day_key("tipday", facts.today())];
    keys.extend(open_plans(facts, rules).map(follow_key));
    keys.extend((0..rules.tips.len()).map(tip_key));
    keys
}

/// A check in on one plan the student mentioned, in the daytime.
pub fn follow_up(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    if !facts.hour_in(10..DAY_ENDS) {
        return Vec::new();
    }
    let Some(plan) = open_plans(facts, rules).find(|memory| !facts.was_sent(&follow_key(memory)))
    else {
        return Vec::new();
    };
    let text = format!(
        "A few days ago you mentioned: {}. How did it go? I can help with the next step.",
        plan.content.trim_end_matches('.')
    );
    vec![Action::send(
        NudgeKind::FollowUp,
        vec![follow_key(plan)],
        text,
    )]
}

/// Plans with no date that are old enough for a follow up and not too old.
fn open_plans<'a>(facts: &'a Facts<'_>, rules: &Rules) -> impl Iterator<Item = &'a Memory> {
    let newest = facts.now - Duration::days(rules.follow_up_days);
    let oldest = facts.now - Duration::days(rules.follow_up_max_days);
    facts.memories.iter().filter(move |memory| {
        memory.kind == MemoryKind::Task
            && memory.expires_at.is_none()
            && memory.created_at <= newest
            && memory.created_at >= oldest
    })
}

/// In a student's first tips_days, one tip a day that was not sent before.
pub fn tips(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let Some(first_seen) = facts.first_seen else {
        return Vec::new();
    };
    let is_new = facts.now - first_seen <= Duration::days(rules.tips_days);
    let today = day_key("tipday", facts.today());
    if !is_new || !facts.hour_in(rules.tip_hour..DAY_ENDS) || facts.was_sent(&today) {
        return Vec::new();
    }
    for (index, tip) in rules.tips.iter().enumerate() {
        let key = tip_key(index);
        if !facts.was_sent(&key) {
            return vec![Action::send(NudgeKind::Tips, vec![today, key], tip.clone())];
        }
    }
    Vec::new()
}
