//! What the rules read about one student: deadlines, memories, and what was already sent.

use std::collections::HashSet;
use std::ops::Range;

use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Timelike, Utc};

use crate::core::types::memory::{Memory, MemoryKind};
use crate::core::types::tools::upcoming::UpcomingItem;
use crate::core::types::tools::{REMEMBER, REMIND};

/// A dated item with the tool of the source it came from.
pub type SourcedItem = (&'static str, UpcomingItem);

/// What the rules read about one student at one moment.
pub struct Facts<'a> {
    /// Now.
    pub now: DateTime<Utc>,
    /// The student's local time zone.
    pub offset: FixedOffset,
    /// Dated items from every upcoming source, with the tool of the source.
    pub items: &'a [SourcedItem],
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

    /// The local day.
    pub fn today(&self) -> NaiveDate {
        self.local().date_naive()
    }

    /// Whether the local hour is in hours.
    pub fn hour_in(&self, hours: Range<u32>) -> bool {
        hours.contains(&self.local().hour())
    }

    /// The local day an item is due.
    pub fn day_of(&self, item: &UpcomingItem) -> NaiveDate {
        item.at.with_timezone(&self.offset).date_naive()
    }

    /// Whether key was sent.
    pub fn was_sent(&self, key: &str) -> bool {
        self.sent.contains(key)
    }

    /// Items due after now and within hours.
    pub fn within(&self, hours: i64) -> impl Iterator<Item = &SourcedItem> {
        self.between(self.now, self.now + Duration::hours(hours))
    }

    /// Items due after from, until included.
    pub fn between(
        &self,
        from: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> impl Iterator<Item = &SourcedItem> {
        self.items
            .iter()
            .filter(move |(_, item)| item.at > from && item.at <= until)
    }

    /// Whether we know who the student is, at least a little.
    pub fn knows_them(&self) -> bool {
        self.memories
            .iter()
            .any(|memory| matches!(memory.kind, MemoryKind::Fact | MemoryKind::Preference))
    }
}

/// Whether an item is the student's own work: not a reminder or a memory.
pub fn is_work(tool: &str) -> bool {
    tool != REMIND && tool != REMEMBER
}
