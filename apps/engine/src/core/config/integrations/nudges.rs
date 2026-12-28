//! When Sparky writes first, and how often.

use serde::Deserialize;

use super::nudge_wording::{
    AFTER_DUE_LINES, BIG_WORK, CALENDAR_PROMPT, EVENT_PROMPT, EXAM_WEEK_LINES, EXAM_WORDS,
    OPPORTUNITY_PROMPT, STUDY_PROMPT, TIPS, WINS_LINES,
};

/// Nudges: notifications Sparky sends on its own, from deadlines, memories and live sources.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Nudges {
    /// Whether the nudge loop and its routes are on. Needs reminders on.
    pub enabled: bool,
    /// Seconds between passes over every student.
    pub tick_secs: u64,
    /// Students with a private conversation in this many days get nudges.
    pub active_days: u32,
    /// Most nudges one student gets in a local day.
    pub daily_cap: usize,
    /// Local hour quiet time starts, until a student sets their own.
    pub quiet_start: u8,
    /// Local hour quiet time ends.
    pub quiet_end: u8,
    /// Local hour the weekday brief goes out from.
    pub brief_hour: u32,
    /// Days ahead the brief and the Sunday plan cover.
    pub brief_days: i64,
    /// Local hour the Sunday plan goes out from.
    pub week_plan_hour: u32,
    /// Hours before a deadline the due soon nudge goes out.
    pub due_soon_hours: i64,
    /// Days before a big assignment the start early nudge goes out.
    pub start_early_days: i64,
    /// Words in a title that make an assignment big.
    pub big_work: Vec<String>,
    /// Days ahead a new assignment is looked for.
    pub new_item_days: i64,
    /// Days after a plan is saved that the follow up goes out.
    pub follow_up_days: i64,
    /// A plan older than this many days gets no follow up.
    pub follow_up_max_days: i64,
    /// Local hour from which the daily event match runs.
    pub event_hour: u32,
    /// Local hour from which the late study check runs, the evening before a deadline.
    pub study_hour: u32,
    /// Local weekday the academic calendar check runs, 1 for Monday to 7 for Sunday.
    pub calendar_weekday: u32,
    /// Local hour from which the academic calendar check runs.
    pub calendar_hour: u32,
    /// Seconds one background run may take.
    pub ask_timeout_secs: u64,
    /// Days a sent key is kept so it is not said again.
    pub keep_days: u32,
    /// What the background agent answers when there is nothing worth sending.
    pub nothing: String,
    /// Instruction for the event match. {nothing} is replaced.
    pub event_prompt: String,
    /// Instruction for the academic calendar check. {nothing} and {already} are replaced.
    pub calendar_prompt: String,
    /// Instruction for the late study check. {nothing}, {item} and {due} are replaced.
    pub study_prompt: String,
    /// Local weekday the openings check runs, 1 for Monday to 7 for Sunday.
    pub opportunity_weekday: u32,
    /// Local hour from which the openings check runs.
    pub opportunity_hour: u32,
    /// Instruction for the openings check. {nothing} and {already} are replaced.
    pub opportunity_prompt: String,
    /// Hours after a big item was due that the check in may still go out.
    pub after_due_hours: i64,
    /// Lines of the after due check in. {title} is replaced.
    pub after_due_lines: Vec<String>,
    /// Words in a title that make an item an exam.
    pub exam_words: Vec<String>,
    /// Exams in the next 7 days that make an exam week. 0 turns it off.
    pub exam_week_min: usize,
    /// Lines of the exam week nudge. {count} and {list} are replaced.
    pub exam_week_lines: Vec<String>,
    /// Local hour the Friday wins go out from.
    pub wins_hour: u32,
    /// Items done this week that make wins worth sending. 0 turns it off.
    pub wins_min: usize,
    /// Lines of the Friday wins. {count} and {list} are replaced.
    pub wins_lines: Vec<String>,
    /// Days after the first chat that tips go out.
    pub tips_days: i64,
    /// Local hour tips go out from.
    pub tip_hour: u32,
    /// The tips, in order, one a day.
    pub tips: Vec<String>,
}

impl Default for Nudges {
    fn default() -> Self {
        Self {
            enabled: true,
            tick_secs: 600,
            active_days: 30,
            daily_cap: 4,
            quiet_start: 22,
            quiet_end: 8,
            brief_hour: 8,
            brief_days: 7,
            week_plan_hour: 18,
            due_soon_hours: 24,
            start_early_days: 3,
            big_work: lines(BIG_WORK),
            new_item_days: 21,
            follow_up_days: 3,
            follow_up_max_days: 10,
            event_hour: 12,
            study_hour: 17,
            calendar_weekday: 1,
            calendar_hour: 10,
            ask_timeout_secs: 120,
            keep_days: 120,
            nothing: "NONE".into(),
            event_prompt: EVENT_PROMPT.into(),
            calendar_prompt: CALENDAR_PROMPT.into(),
            study_prompt: STUDY_PROMPT.into(),
            opportunity_weekday: 3,
            opportunity_hour: 12,
            opportunity_prompt: OPPORTUNITY_PROMPT.into(),
            after_due_hours: 8,
            after_due_lines: lines(AFTER_DUE_LINES),
            exam_words: lines(EXAM_WORDS),
            exam_week_min: 2,
            exam_week_lines: lines(EXAM_WEEK_LINES),
            wins_hour: 15,
            wins_min: 2,
            wins_lines: lines(WINS_LINES),
            tips_days: 14,
            tip_hour: 11,
            tips: lines(TIPS),
        }
    }
}

/// Owned copies of default lines.
fn lines(all: &[&str]) -> Vec<String> {
    all.iter().map(|line| (*line).to_owned()).collect()
}
