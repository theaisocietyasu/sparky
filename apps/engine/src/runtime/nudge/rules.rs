//! The nudges that need no search: worked out from deadlines and memories alone.

// all the "should we say something" logic, and not one model call in here. facts go in, actions
// come out, no db and no clock. thats why its so easy to test: you just make up a monday morning.
//
// every nudge has a key, like due:<this assignment>. once a key was sent its never sent again.
// thats the whole trick behind not repeating yourself.

use std::collections::HashSet;
use std::fmt::Write as _;

use chrono::{DateTime, Datelike, Duration, FixedOffset, NaiveDate, Timelike, Utc, Weekday};

use crate::core::types::memory::{Memory, MemoryKind};
use crate::core::types::nudge::{Nudge, NudgeKind};
use crate::core::types::tools::upcoming::UpcomingItem;
use crate::core::types::tools::{REMEMBER, REMIND};

/// Tool of the Canvas upcoming source; only its items count as new assignments.
pub const CANVAS_TOOL: &str = "canvas_deadlines";

/// Most items one brief or plan lists.
const MAX_LISTED: usize = 8;

/// What the rules read about one student at one moment.
pub struct Facts<'a> {
    /// Now.
    pub now: DateTime<Utc>,
    /// The student's local time zone.
    pub offset: FixedOffset,
    /// Dated items from every upcoming source, with the tool of the source.
    pub items: &'a [(&'static str, UpcomingItem)],
    /// What Sparky remembers about the student.
    pub memories: &'a [Memory],
    /// Keys already sent to the student.
    pub sent: &'a HashSet<String>,
    /// When the student first talked to Sparky, when known.
    pub first_seen: Option<DateTime<Utc>>,
}

impl Facts<'_> {
    /// Now in local time.
    pub fn local(&self) -> DateTime<FixedOffset> {
        self.now.with_timezone(&self.offset)
    }

    /// Items due after now and within hours.
    fn within(&self, hours: i64) -> impl Iterator<Item = &(&'static str, UpcomingItem)> {
        let until = self.now + Duration::hours(hours);
        self.items
            .iter()
            .filter(move |(_, item)| item.at > self.now && item.at <= until)
    }

    /// Whether key was sent.
    fn was_sent(&self, key: &str) -> bool {
        self.sent.contains(key)
    }
}

/// The settings the rules use.
#[derive(Debug, Clone)]
pub struct Rules {
    /// Local hour the weekday brief goes out from.
    pub brief_hour: u32,
    /// Days ahead the brief and the plan cover.
    pub brief_days: i64,
    /// Local hour the Sunday plan goes out from.
    pub week_plan_hour: u32,
    /// Hours before a deadline the due soon nudge goes out.
    pub due_soon_hours: i64,
    /// Days before a big assignment the start early nudge goes out.
    pub start_early_days: i64,
    /// Lowercase words that make an assignment big.
    pub big_work: Vec<String>,
    /// Days ahead a new assignment is looked for.
    pub new_item_days: i64,
    /// Days after a plan is saved that the follow up goes out.
    pub follow_up_days: i64,
    /// A plan older than this gets no follow up.
    pub follow_up_max_days: i64,
    /// Hours after a big item was due that the check in may still go out.
    pub after_due_hours: i64,
    /// Lines of the after due check in, one picked per item. {title} is replaced.
    pub after_due_lines: Vec<String>,
    /// Lowercase words that make an item an exam.
    pub exam_words: Vec<String>,
    /// Exams in the next 7 days that make an exam week.
    pub exam_week_min: usize,
    /// Lines of the exam week nudge. {count} and {list} are replaced.
    pub exam_week_lines: Vec<String>,
    /// Local hour the Friday wins go out from.
    pub wins_hour: u32,
    /// Items done this week that make wins worth sending.
    pub wins_min: usize,
    /// Lines of the Friday wins. {count} and {list} are replaced.
    pub wins_lines: Vec<String>,
    /// Days after the first chat that tips go out.
    pub tips_days: i64,
    /// Local hour tips go out from.
    pub tip_hour: u32,
    /// The tips, in order, each sent once.
    pub tips: Vec<String>,
}

impl Default for Rules {
    fn default() -> Self {
        let lines = |all: &[&str]| all.iter().map(|line| (*line).to_owned()).collect();
        Self {
            brief_hour: 8,
            brief_days: 7,
            week_plan_hour: 18,
            due_soon_hours: 24,
            start_early_days: 3,
            big_work: lines(&["exam", "midterm", "final", "project", "paper", "essay"]),
            new_item_days: 21,
            follow_up_days: 3,
            follow_up_max_days: 10,
            after_due_hours: 8,
            after_due_lines: lines(&["How did {title} go?"]),
            exam_words: lines(&["exam", "midterm", "final", "quiz", "test"]),
            exam_week_min: 2,
            exam_week_lines: lines(&["Exam week: {count} coming up.{list}"]),
            wins_hour: 15,
            wins_min: 2,
            wins_lines: lines(&["You got through {count} things this week.{list}"]),
            tips_days: 14,
            tip_hour: 11,
            tips: Vec::new(),
        }
    }
}

/// What a rule wants done.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Send this nudge.
    Send(Nudge),
    /// Mark these keys sent without saying anything.
    Mark(NudgeKind, Vec<String>),
}

// why write a hash by hand when rust has one? because the rust one is allowed to change between
// versions. these keys live in the db, so if the hash changes everybody gets every old nudge
// again.
/// A short stable key for an item: FNV-1a over its source, title and time.
pub fn item_key(prefix: &str, tool: &str, item: &UpcomingItem) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in tool
        .bytes()
        .chain(item.title.bytes())
        .chain(item.at.timestamp().to_le_bytes())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{prefix}:{hash:016x}")
}

/// Every key the item rules may ask about, so the store is asked once.
pub fn candidate_keys(facts: &Facts<'_>, rules: &Rules) -> Vec<String> {
    let mut keys = Vec::new();
    for (tool, item) in facts.items {
        keys.push(item_key("due", tool, item));
        keys.push(item_key("early", tool, item));
        if *tool == CANVAS_TOOL {
            keys.push(item_key("new", tool, item));
        }
    }
    keys.push(baseline_key(CANVAS_TOOL));
    let local = facts.local();
    keys.push(day_key("brief", local.date_naive()));
    keys.push(week_key("week", local.date_naive()));
    for memory in follow_ups(facts, rules) {
        keys.push(follow_key(memory));
    }
    for (tool, item) in facts.items {
        keys.push(item_key("after", tool, item));
    }
    keys.push(week_key("exams", local.date_naive()));
    keys.push(week_key("wins", local.date_naive()));
    keys.push(day_key("tipday", local.date_naive()));
    keys.extend((0..rules.tips.len()).map(tip_key));
    keys
}

/// The key of one tip.
fn tip_key(index: usize) -> String {
    format!("tip:{index}")
}

// same key -> same wording, different key -> probably another one. so it doesnt sound like a
// robot, without real randomness.
/// One of lines, picked by key so the same nudge reads the same but the next one reads differently.
fn pick<'a>(lines: &'a [String], key: &str) -> Option<&'a str> {
    if lines.is_empty() {
        return None;
    }
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in key.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    let index = usize::try_from(hash % lines.len() as u64).unwrap_or(0);
    lines.get(index).map(String::as_str)
}

/// Items as list lines, each on a new line after a dash.
fn listed(items: &[&UpcomingItem], facts: &Facts<'_>) -> String {
    items
        .iter()
        .take(MAX_LISTED)
        .fold(String::new(), |mut out, item| {
            let _ = write!(out, "\n- {}", line(item, facts));
            out
        })
}

/// The key that says a source's items were seen once.
fn baseline_key(tool: &str) -> String {
    format!("new:baseline:{tool}")
}

/// A key for one local day.
pub fn day_key(prefix: &str, day: NaiveDate) -> String {
    format!("{prefix}:{day}")
}

/// A key for the local week that day is in.
pub fn week_key(prefix: &str, day: NaiveDate) -> String {
    let week = day.iso_week();
    format!("{prefix}:{}-W{:02}", week.year(), week.week())
}

/// The key of a follow up on one memory.
fn follow_key(memory: &Memory) -> String {
    format!("follow:{}", memory.short_id())
}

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
fn line(item: &UpcomingItem, facts: &Facts<'_>) -> String {
    let course = item
        .detail
        .as_deref()
        .map_or_default(|detail| format!(" ({detail})"));
    format!(
        "{}{course}, {}",
        item.title,
        when(item, facts.now, facts.offset)
    )
}

/// A nudge for each item due within due_soon_hours.
pub fn due_soon(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    // A reminder fires on its own, so it gets no second nudge.
    facts
        .within(rules.due_soon_hours)
        .filter(|(tool, item)| *tool != REMIND && !facts.was_sent(&item_key("due", tool, item)))
        .map(|(tool, item)| {
            Action::Send(Nudge {
                kind: NudgeKind::DueSoon,
                keys: vec![item_key("due", tool, item)],
                text: format!(
                    "Heads up: {} is due {}.",
                    item.title,
                    when(item, facts.now, facts.offset)
                ),
            })
        })
        .collect()
}

// the first time we read somebodys canvas, everything is "new", like 40 assignments at once. so
// the first sync sends nothing, it only remembers what was there. from then on new really means
// new.
/// One nudge listing Canvas items that were not there before. The first look only remembers them.
pub fn new_items(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let canvas: Vec<&UpcomingItem> = facts
        .within(rules.new_item_days * 24)
        .filter(|(tool, _)| *tool == CANVAS_TOOL)
        .map(|(_, item)| item)
        .collect();
    let keys = |items: &[&UpcomingItem]| -> Vec<String> {
        items
            .iter()
            .map(|item| item_key("new", CANVAS_TOOL, item))
            .collect()
    };
    let baseline = baseline_key(CANVAS_TOOL);
    if !facts.was_sent(&baseline) {
        let mut all = keys(&canvas);
        all.push(baseline);
        return vec![Action::Mark(NudgeKind::NewItem, all)];
    }
    let fresh: Vec<&UpcomingItem> = canvas
        .into_iter()
        .filter(|item| !facts.was_sent(&item_key("new", CANVAS_TOOL, item)))
        .collect();
    if fresh.is_empty() {
        return Vec::new();
    }
    let listed: Vec<String> = fresh
        .iter()
        .take(MAX_LISTED)
        .map(|item| line(item, facts))
        .collect();
    let text = match listed.as_slice() {
        [one] => format!("New on Canvas: {one}."),
        many => format!("New on Canvas:\n- {}", many.join("\n- ")),
    };
    vec![Action::Send(Nudge {
        kind: NudgeKind::NewItem,
        keys: keys(&fresh),
        text,
    })]
}

/// A nudge for a big assignment or exam start_early_days out, in the daytime.
pub fn start_early(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let hour = facts.local().hour();
    if !(9..21).contains(&hour) {
        return Vec::new();
    }
    let from = facts.now + Duration::days(rules.start_early_days - 1);
    let until = facts.now + Duration::days(rules.start_early_days);
    facts.items
        .iter()
        .filter(|(tool, item)| {
            *tool != REMEMBER
                && *tool != REMIND
                && item.at > from
                && item.at <= until
                && is_big(&item.title, &rules.big_work)
                && !facts.was_sent(&item_key("early", tool, item))
        })
        .take(1)
        .map(|(tool, item)| {
            Action::Send(Nudge {
                kind: NudgeKind::StartEarly,
                keys: vec![item_key("early", tool, item)],
                text: format!(
                    "{} is due {}. Starting it today makes the week a lot easier. Want me to set a reminder to work on it?",
                    item.title,
                    when(item, facts.now, facts.offset)
                ),
            })
        })
        .collect()
}

/// Whether a title names big work.
fn is_big(title: &str, words: &[String]) -> bool {
    let lower = title.to_lowercase();
    lower
        .split(|character: char| !character.is_alphanumeric())
        .any(|word| {
            words
                .iter()
                .any(|big| word == big || word == format!("{big}s"))
        })
}

/// Plans with no date that are old enough for a follow up and not too old.
fn follow_ups<'a>(facts: &'a Facts<'_>, rules: &Rules) -> impl Iterator<Item = &'a Memory> {
    let newest = facts.now - Duration::days(rules.follow_up_days);
    let oldest = facts.now - Duration::days(rules.follow_up_max_days);
    facts.memories.iter().filter(move |memory| {
        memory.kind == MemoryKind::Task
            && memory.expires_at.is_none()
            && memory.created_at <= newest
            && memory.created_at >= oldest
    })
}

/// A check in on one plan the student mentioned, in the daytime.
pub fn follow_up(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let hour = facts.local().hour();
    if !(10..20).contains(&hour) {
        return Vec::new();
    }
    follow_ups(facts, rules)
        .filter(|memory| !facts.was_sent(&follow_key(memory)))
        .take(1)
        .map(|memory| {
            Action::Send(Nudge {
                kind: NudgeKind::FollowUp,
                keys: vec![follow_key(memory)],
                text: format!(
                    "A few days ago you mentioned: {}. How did it go? I can help with the next step.",
                    memory.content.trim_end_matches('.')
                ),
            })
        })
        .collect()
}

/// The weekday morning brief: what is due today and this week.
pub fn brief(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let local = facts.local();
    let weekday = !matches!(local.weekday(), Weekday::Sat | Weekday::Sun);
    let key = day_key("brief", local.date_naive());
    if !weekday
        || !(rules.brief_hour..rules.brief_hour + 3).contains(&local.hour())
        || facts.was_sent(&key)
    {
        return Vec::new();
    }
    let today = local.date_naive();
    let items: Vec<&UpcomingItem> = facts
        .within(rules.brief_days * 24)
        .map(|(_, item)| item)
        .collect();
    if items.is_empty() {
        return Vec::new();
    }
    let (now, later): (Vec<&UpcomingItem>, Vec<&UpcomingItem>) = items
        .into_iter()
        .partition(|item| item.at.with_timezone(&facts.offset).date_naive() == today);
    let mut text = String::from("Good morning!");
    if now.is_empty() {
        text.push_str(" Nothing is due today.");
    } else {
        text.push_str(" Due today:");
        for item in now.iter().take(MAX_LISTED) {
            let _ = write!(text, "\n- {}", line(item, facts));
        }
    }
    if !later.is_empty() {
        text.push_str("\nLater this week:");
        for item in later.iter().take(MAX_LISTED.saturating_sub(now.len())) {
            let _ = write!(text, "\n- {}", line(item, facts));
        }
    }
    vec![Action::Send(Nudge {
        kind: NudgeKind::Brief,
        keys: vec![key],
        text,
    })]
}

/// The Sunday evening plan: the week ahead, day by day.
pub fn week_plan(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let local = facts.local();
    let next = local.date_naive() + Duration::days(1);
    let key = week_key("week", next);
    if local.weekday() != Weekday::Sun
        || local.hour() < rules.week_plan_hour
        || facts.was_sent(&key)
    {
        return Vec::new();
    }
    let mut items: Vec<&UpcomingItem> = facts
        .within(rules.brief_days * 24)
        .map(|(_, item)| item)
        .collect();
    if items.is_empty() {
        return Vec::new();
    }
    items.sort_by_key(|item| item.at);
    let mut text = String::from("Your week ahead:");
    let mut day: Option<NaiveDate> = None;
    for item in items.iter().take(MAX_LISTED) {
        let on = item.at.with_timezone(&facts.offset).date_naive();
        if day != Some(on) {
            let _ = write!(text, "\n{}", on.format("%A"));
            day = Some(on);
        }
        let _ = write!(text, "\n- {}", line(item, facts));
    }
    if items.len() > MAX_LISTED {
        let _ = write!(text, "\nand {} more.", items.len() - MAX_LISTED);
    }
    vec![Action::Send(Nudge {
        kind: NudgeKind::WeekPlan,
        keys: vec![key],
        text,
    })]
}

/// Whether an item is the student's own work: not a reminder or a memory.
fn is_work(tool: &str) -> bool {
    tool != REMIND && tool != REMEMBER
}

// we cant see in canvas if you handed it in, the calendar feed only has dates. so we ask "how did
// it go" and never claim that you missed it.
/// A check in on one big item a few hours after it was due, in the daytime.
pub fn after_due(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    if !(10..21).contains(&facts.local().hour()) {
        return Vec::new();
    }
    let from = facts.now - Duration::hours(rules.after_due_hours);
    let until = facts.now - Duration::hours(1);
    facts
        .items
        .iter()
        .filter(|(tool, item)| {
            is_work(tool)
                && item.at > from
                && item.at <= until
                && is_big(&item.title, &rules.big_work)
                && !facts.was_sent(&item_key("after", tool, item))
        })
        .take(1)
        .filter_map(|(tool, item)| {
            let key = item_key("after", tool, item);
            let text = pick(&rules.after_due_lines, &key)?.replace("{title}", &item.title);
            Some(Action::Send(Nudge {
                kind: NudgeKind::AfterDue,
                keys: vec![key],
                text,
            }))
        })
        .collect()
}

/// The exams due in the next 7 days, soonest first.
fn exams<'a>(facts: &'a Facts<'_>, rules: &Rules) -> Vec<&'a UpcomingItem> {
    facts
        .within(7 * 24)
        .filter(|(tool, item)| is_work(tool) && is_big(&item.title, &rules.exam_words))
        .map(|(_, item)| item)
        .collect()
}

// during exams nobody wants to hear about a club social, so this also silences the fun stuff.
/// Whether the coming 7 days hold an exam week.
pub fn exam_week_on(facts: &Facts<'_>, rules: &Rules) -> bool {
    rules.exam_week_min > 0 && exams(facts, rules).len() >= rules.exam_week_min
}

/// One nudge a week when several exams are close: the list and an offer to plan.
pub fn exam_week(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let local = facts.local();
    let key = week_key("exams", local.date_naive());
    if !(9..20).contains(&local.hour()) || facts.was_sent(&key) || !exam_week_on(facts, rules) {
        return Vec::new();
    }
    let list = exams(facts, rules);
    let Some(line) = pick(&rules.exam_week_lines, &key) else {
        return Vec::new();
    };
    let text = line
        .replace("{count}", &list.len().to_string())
        .replace("{list}", &listed(&list, facts));
    vec![Action::Send(Nudge {
        kind: NudgeKind::ExamWeek,
        keys: vec![key],
        text,
    })]
}

/// Friday afternoon: what was due since Monday, as something done.
pub fn wins(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let local = facts.local();
    let key = week_key("wins", local.date_naive());
    if local.weekday() != Weekday::Fri || local.hour() < rules.wins_hour || facts.was_sent(&key) {
        return Vec::new();
    }
    let monday =
        local.date_naive() - Duration::days(i64::from(local.weekday().num_days_from_monday()));
    let done: Vec<&UpcomingItem> = facts
        .items
        .iter()
        .filter(|(tool, item)| {
            is_work(tool)
                && item.at <= facts.now
                && item.at.with_timezone(&facts.offset).date_naive() >= monday
        })
        .map(|(_, item)| item)
        .collect();
    if rules.wins_min == 0 || done.len() < rules.wins_min {
        return Vec::new();
    }
    let Some(line) = pick(&rules.wins_lines, &key) else {
        return Vec::new();
    };
    let names = done
        .iter()
        .take(MAX_LISTED)
        .fold(String::new(), |mut out, item| {
            let _ = write!(out, "\n- {}", item.title);
            out
        });
    let text = line
        .replace("{count}", &done.len().to_string())
        .replace("{list}", &names);
    vec![Action::Send(Nudge {
        kind: NudgeKind::Wins,
        keys: vec![key],
        text,
    })]
}

/// In a student's first tips_days, one tip a day that was not sent before.
pub fn tips(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let Some(first) = facts.first_seen else {
        return Vec::new();
    };
    let local = facts.local();
    let day = day_key("tipday", local.date_naive());
    if facts.now - first > Duration::days(rules.tips_days)
        || !(rules.tip_hour..20).contains(&local.hour())
        || facts.was_sent(&day)
    {
        return Vec::new();
    }
    rules
        .tips
        .iter()
        .enumerate()
        .find(|(item, _)| !facts.was_sent(&tip_key(*item)))
        .map(|(item, tip)| {
            Action::Send(Nudge {
                kind: NudgeKind::Tips,
                keys: vec![day.clone(), tip_key(item)],
                text: tip.clone(),
            })
        })
        .into_iter()
        .collect()
}

/// Every rule in the order nudges are worth sending: the most urgent first.
pub fn all(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let mut out = Vec::new();
    out.extend(due_soon(facts, rules));
    out.extend(new_items(facts, rules));
    out.extend(exam_week(facts, rules));
    out.extend(start_early(facts, rules));
    out.extend(after_due(facts, rules));
    out.extend(follow_up(facts, rules));
    out.extend(brief(facts, rules));
    out.extend(week_plan(facts, rules));
    out.extend(wins(facts, rules));
    out.extend(tips(facts, rules));
    out
}
