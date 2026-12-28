//! How a nudge says things: when something is due, an item as a line, one of several wordings.

use std::fmt::Write as _;

use chrono::{DateTime, FixedOffset, Timelike, Utc};

use super::facts::Facts;
use super::keys::stable_hash;
use crate::core::types::tools::upcoming::UpcomingItem;

/// Most items one nudge lists.
pub const MAX_LISTED: usize = 8;

/// When an item is due, as a student says it: today at 11:59 PM, tomorrow, Fri Nov 7 at 5 PM.
pub fn when(item: &UpcomingItem, now: DateTime<Utc>, offset: FixedOffset) -> String {
    let at = item.at.with_timezone(&offset);
    let today = now.with_timezone(&offset).date_naive();
    let day = at.date_naive();
    let name = if day == today {
        "today".to_owned()
    } else if Some(day) == today.succ_opt() {
        "tomorrow".to_owned()
    } else {
        at.format("%a %b %-d").to_string()
    };
    if item.all_day {
        return name;
    }
    let time = if at.minute() == 0 {
        at.format("%-I %p").to_string()
    } else {
        at.format("%-I:%M %p").to_string()
    };
    format!("{name} at {time}")
}

/// An item as one line: title, course, and when.
pub fn item_line(item: &UpcomingItem, facts: &Facts<'_>) -> String {
    let course = item
        .detail
        .as_deref()
        .map_or_default(|detail| format!(" ({detail})"));
    let due = when(item, facts.now, facts.offset);
    format!("{}{course}, {due}", item.title)
}

/// The first few lines as a list, each on a new line after a dash.
pub fn dash_list(lines: impl Iterator<Item = String>, limit: usize) -> String {
    let mut list = String::new();
    for line in lines.take(limit) {
        let _ = write!(list, "\n- {line}");
    }
    list
}

/// The first few items as a list, each with its course and when it is due.
pub fn item_list(items: &[&UpcomingItem], limit: usize, facts: &Facts<'_>) -> String {
    dash_list(items.iter().map(|item| item_line(item, facts)), limit)
}

// same key -> same wording, different key -> probably another one. so it doesnt sound like a
// robot, without real randomness.
/// One of lines, picked by key so the same nudge reads the same but the next one reads differently.
pub fn pick_line<'a>(lines: &'a [String], key: &str) -> Option<&'a str> {
    if lines.is_empty() {
        return None;
    }
    let hash = stable_hash(key.bytes());
    let index = usize::try_from(hash % lines.len() as u64).unwrap_or(0);
    lines.get(index).map(String::as_str)
}
