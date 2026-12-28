//! DayWindow: how far ahead a dated list looks, and how one line of it reads.

use std::fmt::Write as _;

use chrono::{DateTime, FixedOffset, Utc};
use serde_json::{Value, json};

use crate::core::types::tools::ToolError;
use crate::core::types::tools::upcoming::UpcomingItem;

/// How many days a call covers, and how many items it returns.
#[derive(Debug, Clone, Copy)]
pub struct DayWindow {
    /// Days ahead when the model gives none.
    pub default_days: u32,
    /// Most days ahead one call may cover.
    pub max_days: u32,
    /// Most items returned.
    pub max_items: usize,
}

impl DayWindow {
    /// The parameters of a tool that takes days and nothing else.
    pub(crate) fn schema(&self) -> Value {
        json!({
            "type": "object",
            "properties": {
                "days": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": self.max_days,
                    "description": format!(
                        "Days ahead to cover, from now. Default {}.",
                        self.default_days
                    ),
                }
            }
        })
    }

    /// The days argument, or the default.
    pub(crate) fn days(&self, args: &Value) -> Result<u32, ToolError> {
        let days = match args.get("days") {
            None | Some(Value::Null) => return Ok(self.default_days),
            Some(days) => days.as_u64().and_then(|days| u32::try_from(days).ok()),
        };
        match days {
            Some(days) if (1..=self.max_days).contains(&days) => Ok(days),
            _ => Err(ToolError::InvalidArguments(format!(
                "days must be a whole number from 1 to {}",
                self.max_days
            ))),
        }
    }
}

/// One item as a line of the list: when, where it came from, what it is, and its link.
pub(crate) fn item_line(item: &UpcomingItem, source: Option<&str>, offset: FixedOffset) -> String {
    let mut line = local_time(item.at, item.all_day, offset);
    if let Some(source) = source {
        let _ = write!(line, " [{source}]");
    }
    let _ = write!(line, " {}", item.title);
    if let Some(detail) = &item.detail {
        let _ = write!(line, " ({detail})");
    }
    if let Some(url) = &item.url {
        let _ = write!(line, " {url}");
    }
    line
}

/// The local day, and the hour unless it takes the whole day.
fn local_time(at: DateTime<Utc>, all_day: bool, offset: FixedOffset) -> String {
    let format = if all_day {
        "%a %Y-%m-%d"
    } else {
        "%a %Y-%m-%d %H:%M"
    };
    at.with_timezone(&offset).format(format).to_string()
}
