//! The integrations: Canvas, upcoming, reminders and nudges.

use super::{ensure, is_blank};
use crate::core::config::{Canvas, Config, ConfigError, Nudges, Reminders, Upcoming};

/// Last hour of a day.
const LAST_HOUR: u32 = 23;

/// Rejects an integration that is on and could never work.
pub(super) fn validate(config: &Config) -> Result<(), ConfigError> {
    if config.canvas.enabled {
        validate_canvas(&config.canvas)?;
    }
    if config.upcoming.enabled {
        validate_upcoming(&config.upcoming)?;
    }
    if config.reminders.enabled {
        validate_reminders(&config.reminders)?;
    }
    if config.nudges.enabled {
        validate_nudge_times(&config.nudges)?;
        validate_nudge_limits(&config.nudges)?;
    }
    Ok(())
}

fn validate_canvas(canvas: &Canvas) -> Result<(), ConfigError> {
    ensure(
        !canvas.hosts.is_empty() && !canvas.hosts.iter().any(|host| is_blank(host)),
        "canvas: hosts must name at least one host and no empty one",
    )?;
    ensure(
        canvas.timeout_secs > 0 && canvas.max_bytes > 0 && canvas.max_items > 0,
        "canvas: timeout_secs, max_bytes and max_items must be at least 1",
    )?;
    ensure(
        (1..=canvas.max_days).contains(&canvas.default_days),
        "canvas: default_days must be from 1 to max_days",
    )
}

fn validate_upcoming(upcoming: &Upcoming) -> Result<(), ConfigError> {
    ensure(
        (1..=upcoming.max_days).contains(&upcoming.default_days),
        "upcoming: default_days must be from 1 to max_days",
    )?;
    ensure(
        upcoming.max_items > 0,
        "upcoming: max_items must be at least 1",
    )
}

fn validate_reminders(reminders: &Reminders) -> Result<(), ConfigError> {
    ensure(
        reminders.tick_secs > 0
            && reminders.max_per_user > 0
            && reminders.max_chars > 0
            && reminders.max_days_ahead > 0
            && reminders.keep_days > 0
            && reminders.list_limit > 0,
        "reminders: every limit must be at least 1",
    )
}

/// Rejects an hour or a weekday that does not exist.
fn validate_nudge_times(nudges: &Nudges) -> Result<(), ConfigError> {
    let hours = [
        u32::from(nudges.quiet_start),
        u32::from(nudges.quiet_end),
        nudges.brief_hour,
        nudges.week_plan_hour,
        nudges.event_hour,
        nudges.study_hour,
        nudges.calendar_hour,
        nudges.opportunity_hour,
        nudges.wins_hour,
        nudges.tip_hour,
    ];
    ensure(
        hours.iter().all(|hour| *hour <= LAST_HOUR),
        "nudges: every hour must be 0 to 23",
    )?;
    let weekdays = 1..=7;
    ensure(
        weekdays.contains(&nudges.calendar_weekday)
            && weekdays.contains(&nudges.opportunity_weekday),
        "nudges: calendar_weekday and opportunity_weekday must be 1 for Monday to 7 for Sunday",
    )
}

/// Rejects nudge settings that could never send.
fn validate_nudge_limits(nudges: &Nudges) -> Result<(), ConfigError> {
    ensure(
        nudges.tick_secs > 0
            && nudges.active_days > 0
            && nudges.ask_timeout_secs > 0
            && nudges.keep_days > 0,
        "nudges: tick_secs, active_days, ask_timeout_secs and keep_days must be at least 1",
    )?;
    ensure(
        nudges.after_due_hours >= 2 && nudges.tips_days >= 1,
        "nudges: after_due_hours must be at least 2 and tips_days at least 1",
    )?;
    ensure(
        nudges.brief_days >= 1
            && nudges.due_soon_hours >= 1
            && nudges.start_early_days >= 1
            && nudges.new_item_days >= 1,
        "nudges: brief_days, due_soon_hours, start_early_days and new_item_days must be at least 1",
    )?;
    ensure(
        nudges.follow_up_days >= 1 && nudges.follow_up_max_days > nudges.follow_up_days,
        "nudges: follow_up_max_days must be more than follow_up_days, which must be at least 1",
    )?;
    ensure(!is_blank(&nudges.nothing), "nudges: nothing is empty")
}
