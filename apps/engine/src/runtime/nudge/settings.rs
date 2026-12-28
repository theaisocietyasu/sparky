//! The settings of the nudge loop.

use std::time::Duration;

use chrono::FixedOffset;

use super::rules::Rules;
use crate::core::types::nudge::NudgePrefs;

/// Settings of the loop beside the rules.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The rules that need no search.
    pub rules: Rules,
    /// Students active in this many days get nudges.
    pub active_days: i64,
    /// Most nudges a student gets in a local day.
    pub daily_cap: usize,
    /// Quiet time and kinds for a student who set nothing.
    pub defaults: NudgePrefs,
    /// The student's local time zone.
    pub offset: FixedOffset,
    /// Local hour the event match runs from.
    pub event_hour: u32,
    /// Local hour the late study check runs from.
    pub study_hour: u32,
    /// Local weekday of the calendar check, 1 for Monday.
    pub calendar_weekday: u32,
    /// Local hour the calendar check runs from.
    pub calendar_hour: u32,
    /// Budget for one background run.
    pub ask_timeout: Duration,
    /// Days a sent key is kept.
    pub keep_days: i64,
    /// What the background agent answers when nothing is worth sending.
    pub nothing: String,
    /// Instruction of the event match.
    pub event_prompt: String,
    /// Instruction of the calendar check.
    pub calendar_prompt: String,
    /// Instruction of the late study check.
    pub study_prompt: String,
    /// Local weekday of the openings check, 1 for Monday. 0 never runs it.
    pub opportunity_weekday: u32,
    /// Local hour the openings check runs from.
    pub opportunity_hour: u32,
    /// Instruction of the openings check.
    pub opportunity_prompt: String,
}
