//! The rules about a whole day or week: morning brief, Sunday plan, exam week, Friday wins.

use std::fmt::Write as _;

use chrono::{Datelike, Duration, NaiveDate, Timelike, Weekday};

use super::deadlines::names_any;
use super::facts::{Facts, is_work};
use super::keys::{day_key, week_key};
use super::settings::Rules;
use super::wording::{MAX_LISTED, dash_list, item_line, item_list, pick_line};
use super::{Action, DAY_ENDS};
use crate::core::types::nudge::NudgeKind;
use crate::core::types::tools::upcoming::UpcomingItem;

/// Hours after brief_hour the morning brief may still go out.
const BRIEF_WINDOW_HOURS: u32 = 3;
/// How far ahead an exam counts for an exam week.
const EXAM_WEEK_HOURS: i64 = 7 * 24;

/// The keys these rules may ask about.
pub(super) fn candidate_keys(facts: &Facts<'_>) -> Vec<String> {
    let today = facts.today();
    vec![
        day_key("brief", today),
        week_plan_key(facts),
        week_key("exams", today),
        week_key("wins", today),
    ]
}

/// The weekday morning brief: what is due today and this week.
pub fn brief(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let today = facts.today();
    let key = day_key("brief", today);
    let weekend = matches!(today.weekday(), Weekday::Sat | Weekday::Sun);
    let morning = rules.brief_hour..rules.brief_hour + BRIEF_WINDOW_HOURS;
    if weekend || !facts.hour_in(morning) || facts.was_sent(&key) {
        return Vec::new();
    }
    let items = coming_up(facts, rules);
    if items.is_empty() {
        return Vec::new();
    }
    let (due_today, due_later): (Vec<&UpcomingItem>, Vec<&UpcomingItem>) = items
        .into_iter()
        .partition(|item| facts.day_of(item) == today);
    let mut text = String::from("Good morning!");
    if due_today.is_empty() {
        text.push_str(" Nothing is due today.");
    } else {
        text.push_str(" Due today:");
        text.push_str(&item_list(&due_today, MAX_LISTED, facts));
    }
    if !due_later.is_empty() {
        let room = MAX_LISTED.saturating_sub(due_today.len());
        text.push_str("\nLater this week:");
        text.push_str(&item_list(&due_later, room, facts));
    }
    vec![Action::send(NudgeKind::Brief, vec![key], text)]
}

/// The Sunday evening plan: the week ahead, day by day.
pub fn week_plan(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let local = facts.local();
    let key = week_plan_key(facts);
    if local.weekday() != Weekday::Sun
        || local.hour() < rules.week_plan_hour
        || facts.was_sent(&key)
    {
        return Vec::new();
    }
    let mut items = coming_up(facts, rules);
    if items.is_empty() {
        return Vec::new();
    }
    items.sort_by_key(|item| item.at);
    let mut text = String::from("Your week ahead:");
    let mut current_day: Option<NaiveDate> = None;
    for item in items.iter().take(MAX_LISTED) {
        let day = facts.day_of(item);
        if current_day != Some(day) {
            let _ = write!(text, "\n{}", day.format("%A"));
            current_day = Some(day);
        }
        let _ = write!(text, "\n- {}", item_line(item, facts));
    }
    if items.len() > MAX_LISTED {
        let _ = write!(text, "\nand {} more.", items.len() - MAX_LISTED);
    }
    vec![Action::send(NudgeKind::WeekPlan, vec![key], text)]
}

// on sunday the plan is about the week that starts tomorrow, so the key is tomorrows week. the
// loop asks the db with this same function. it used to ask for todays week, never found the plan
// it just sent, and sent it again on every pass until the daily cap.
/// The key of the plan for the week tomorrow is in.
fn week_plan_key(facts: &Facts<'_>) -> String {
    week_key("week", facts.today() + Duration::days(1))
}

/// Everything due in the days the brief and the plan cover.
fn coming_up<'a>(facts: &'a Facts<'_>, rules: &Rules) -> Vec<&'a UpcomingItem> {
    facts
        .within(rules.brief_days * 24)
        .map(|(_, item)| item)
        .collect()
}

/// One nudge a week when several exams are close: the list and an offer to plan.
pub fn exam_week(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let key = week_key("exams", facts.today());
    if !facts.hour_in(9..DAY_ENDS) || facts.was_sent(&key) || !is_exam_week(facts, rules) {
        return Vec::new();
    }
    let Some(line) = pick_line(&rules.exam_week_lines, &key) else {
        return Vec::new();
    };
    let exams = exams(facts, rules);
    let text = line
        .replace("{count}", &exams.len().to_string())
        .replace("{list}", &item_list(&exams, MAX_LISTED, facts));
    vec![Action::send(NudgeKind::ExamWeek, vec![key], text)]
}

// during exams nobody wants to hear about a club social, so this also silences the fun stuff.
/// Whether the coming 7 days hold an exam week.
pub fn is_exam_week(facts: &Facts<'_>, rules: &Rules) -> bool {
    rules.exam_week_min > 0 && exams(facts, rules).len() >= rules.exam_week_min
}

/// The exams due in the next 7 days, soonest first.
fn exams<'a>(facts: &'a Facts<'_>, rules: &Rules) -> Vec<&'a UpcomingItem> {
    facts
        .within(EXAM_WEEK_HOURS)
        .filter(|(tool, item)| is_work(tool) && names_any(&item.title, &rules.exam_words))
        .map(|(_, item)| item)
        .collect()
}

/// Friday afternoon: what was due since Monday, as something done.
pub fn wins(facts: &Facts<'_>, rules: &Rules) -> Vec<Action> {
    let local = facts.local();
    let today = facts.today();
    let key = week_key("wins", today);
    if local.weekday() != Weekday::Fri || local.hour() < rules.wins_hour || facts.was_sent(&key) {
        return Vec::new();
    }
    let monday = today - Duration::days(i64::from(today.weekday().num_days_from_monday()));
    let done: Vec<&UpcomingItem> = facts
        .items
        .iter()
        .filter(|(tool, item)| {
            is_work(tool) && item.at <= facts.now && facts.day_of(item) >= monday
        })
        .map(|(_, item)| item)
        .collect();
    if rules.wins_min == 0 || done.len() < rules.wins_min {
        return Vec::new();
    }
    let Some(line) = pick_line(&rules.wins_lines, &key) else {
        return Vec::new();
    };
    let titles = done.iter().map(|item| item.title.clone());
    let text = line
        .replace("{count}", &done.len().to_string())
        .replace("{list}", &dash_list(titles, MAX_LISTED));
    vec![Action::send(NudgeKind::Wins, vec![key], text)]
}
