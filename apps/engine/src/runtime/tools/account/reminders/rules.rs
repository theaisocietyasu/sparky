//! What may be a reminder: the checks remind makes before it writes.

use chrono::{DateTime, Duration, FixedOffset, NaiveDateTime, TimeZone, Utc};
use serde::Deserialize;

use crate::core::types::reminder::{NewReminder, Repeat};
use crate::runtime::tools::text::one_line;

/// The arguments of remind.
#[derive(Debug, Deserialize)]
pub struct RemindArgs {
    /// What to remind the student of.
    pub text: String,
    /// Local date and time, YYYY-MM-DD HH:MM.
    #[serde(default)]
    pub at: Option<String>,
    /// Minutes from now.
    #[serde(default)]
    pub in_minutes: Option<i64>,
    /// How often it comes back.
    #[serde(default)]
    pub repeat: Option<Repeat>,
}

/// What remind checks before it writes.
#[derive(Debug, Clone, Copy)]
pub struct RemindRules {
    /// Longest reminder text, in characters.
    pub max_chars: usize,
    /// Most days ahead a reminder may be set.
    pub max_days_ahead: u32,
    /// The offset local times are read in.
    pub offset: FixedOffset,
}

// everything the model could get wrong gets checked here with a plain sentence as the answer.
// "that time has already passed" goes back to the model, it reads it and fixes its own call. so
// errors here are written for the model, not for a log.
impl RemindRules {
    /// The reminder to keep, or why it is refused.
    pub fn check(&self, args: &RemindArgs, now: DateTime<Utc>) -> Result<NewReminder, String> {
        let text = one_line(&args.text);
        if text.is_empty() {
            return Err("the text is empty".into());
        }
        if text.chars().count() > self.max_chars {
            return Err(format!(
                "the text is longer than {} characters",
                self.max_chars
            ));
        }
        let due_at = self.due_at(args, now)?;
        if due_at <= now {
            return Err("that time has already passed".into());
        }
        if due_at > now + Duration::days(i64::from(self.max_days_ahead)) {
            return Err(format!(
                "a reminder can be at most {} days ahead",
                self.max_days_ahead
            ));
        }
        Ok(NewReminder {
            text,
            due_at,
            repeat: args.repeat.unwrap_or(Repeat::Once),
        })
    }

    /// When it is due, from the one of at and in_minutes that was given.
    fn due_at(&self, args: &RemindArgs, now: DateTime<Utc>) -> Result<DateTime<Utc>, String> {
        let at = args.at.as_deref().unwrap_or_default().trim();
        match (at.is_empty(), args.in_minutes) {
            (false, None) => self.parse_local(at),
            (true, Some(minutes)) if minutes > 0 => Ok(now + Duration::minutes(minutes)),
            (true, Some(_)) => Err("in_minutes must be at least 1".into()),
            _ => Err("give either at or in_minutes".into()),
        }
    }

    // the model talks in local time ("tomorrow 9am"), the db stores utc. convert once on the way
    // in and once on the way out, nowhere else.
    /// A local YYYY-MM-DD HH:MM in UTC.
    fn parse_local(&self, at: &str) -> Result<DateTime<Utc>, String> {
        let naive = NaiveDateTime::parse_from_str(at, "%Y-%m-%d %H:%M")
            .map_err(|_| "at must be YYYY-MM-DD HH:MM".to_owned())?;
        self.offset
            .from_local_datetime(&naive)
            .single()
            .map(|time| time.with_timezone(&Utc))
            .ok_or_else(|| "at is not a valid local time".to_owned())
    }

    /// A time as the student reads it.
    pub fn render_time(&self, at: DateTime<Utc>) -> String {
        at.with_timezone(&self.offset)
            .format("%A %-d %B, %-I:%M %p")
            .to_string()
    }
}
