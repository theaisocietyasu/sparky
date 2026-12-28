//! How values go into a column and come back out, the same way for every table.

use chrono::{DateTime, SecondsFormat, Utc};
use sqlx::Row as _;
use sqlx::sqlite::SqliteRow;

use crate::core::types::store::StoreError;

// with this one a failed query is just a ? in every file of this folder.
impl From<sqlx::Error> for StoreError {
    fn from(error: sqlx::Error) -> Self {
        Self::Database(error.to_string())
    }
}

/// A StoreError saying what could not be read or written, and why.
pub(super) fn column_error(what: &str, error: impl std::fmt::Display) -> StoreError {
    StoreError::Database(format!("{what}: {error}"))
}

// times are stored as text. works because this format sorts alphabetically in the same order as
// in time, so due_at <= ? just works in sql. thats also why it always has to be written in
// exactly this one format.
/// A time as stored: RFC 3339 UTC with microseconds, so text order is time order.
pub(super) fn stamp(at: DateTime<Utc>) -> String {
    at.to_rfc3339_opts(SecondsFormat::Micros, true)
}

/// A stored time.
pub(super) fn parse_stamp(text: &str) -> Result<DateTime<Utc>, StoreError> {
    DateTime::parse_from_rfc3339(text)
        .map(|time| time.with_timezone(&Utc))
        .map_err(|error| column_error(&format!("time {text}"), error))
}

/// The time in a column that always holds one.
pub(super) fn read_stamp(row: &SqliteRow, column: &str) -> Result<DateTime<Utc>, StoreError> {
    let text: String = row.try_get(column)?;
    parse_stamp(&text)
}

/// The time in a column that may be empty.
pub(super) fn read_optional_stamp(
    row: &SqliteRow,
    column: &str,
) -> Result<Option<DateTime<Utc>>, StoreError> {
    let text: Option<String> = row.try_get(column)?;
    text.as_deref().map(parse_stamp).transpose()
}

/// A count of rows as SQL takes it.
pub(super) fn row_limit(limit: usize) -> i64 {
    i64::try_from(limit).unwrap_or(i64::MAX)
}
