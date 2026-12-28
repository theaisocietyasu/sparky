//! Date math: the gap between two dates, a date moved by days, or the weekday of one.

// "how many days until the final" is the same kind of question as 17% of 2,340, and models get it
// wrong the same way.

use chrono::{Duration, NaiveDate};
use serde_json::Value;

use crate::runtime::tools::args::find_text;

/// Largest day count a date may move by.
const MAX_DAYS: i64 = 36_600;

/// The answer to a date question, or what is wrong with it.
pub(super) fn answer_dates(args: &Value, today: NaiveDate) -> Result<String, String> {
    let from = find_date(args, "from", today)?.ok_or("from is required for date math")?;
    if let Some(to) = find_date(args, "to", today)? {
        let days = (to - from).num_days();
        return Ok(format!(
            "From {} to {} is {days} days ({}).",
            describe(from),
            describe(to),
            in_weeks(days)
        ));
    }
    if let Some(days) = args.get("add_days").and_then(Value::as_i64) {
        return Ok(format!(
            "{days} days from {} is {}.",
            describe(from),
            describe(move_by(from, days)?)
        ));
    }
    Ok(format!("{from} is a {}.", weekday(from)))
}

/// A date argument: YYYY-MM-DD or today. None when it is missing or blank.
fn find_date(args: &Value, name: &str, today: NaiveDate) -> Result<Option<NaiveDate>, String> {
    let Some(text) = find_text(args, name) else {
        return Ok(None);
    };
    if text.eq_ignore_ascii_case("today") {
        return Ok(Some(today));
    }
    match NaiveDate::parse_from_str(text, "%Y-%m-%d") {
        Ok(date) => Ok(Some(date)),
        Err(_) => Err(format!("{name} must be YYYY-MM-DD or today")),
    }
}

/// The date that many days later, or earlier when days is negative.
fn move_by(date: NaiveDate, days: i64) -> Result<NaiveDate, String> {
    if days.abs() > MAX_DAYS {
        return Err(format!("add_days must be within {MAX_DAYS}"));
    }
    date.checked_add_signed(Duration::days(days))
        .ok_or_else(|| "that date is out of range".into())
}

/// A date with its weekday.
fn describe(date: NaiveDate) -> String {
    format!("{date} ({})", weekday(date))
}

/// The full English name of the weekday.
fn weekday(date: NaiveDate) -> String {
    date.format("%A").to_string()
}

/// A day count as weeks and days.
fn in_weeks(days: i64) -> String {
    let days = days.abs();
    format!("{} weeks and {} days", days / 7, days % 7)
}
