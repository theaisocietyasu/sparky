//! The key of every nudge. A key that was sent is never sent again.

use chrono::{Datelike, NaiveDate};

use crate::core::types::memory::Memory;
use crate::core::types::tools::upcoming::UpcomingItem;

/// Where an FNV-1a hash starts.
const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;
/// What an FNV-1a hash is multiplied by for every byte.
const FNV_PRIME: u64 = 0x0100_0000_01b3;

/// A short stable key for an item, from its source, title and time.
pub fn item_key(prefix: &str, tool: &str, item: &UpcomingItem) -> String {
    let bytes = tool
        .bytes()
        .chain(item.title.bytes())
        .chain(item.at.timestamp().to_le_bytes());
    let hash = stable_hash(bytes);
    format!("{prefix}:{hash:016x}")
}

/// The key that says a source's items were seen once.
pub fn baseline_key(tool: &str) -> String {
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
pub fn follow_key(memory: &Memory) -> String {
    format!("follow:{}", memory.short_id())
}

/// The key of one tip.
pub fn tip_key(index: usize) -> String {
    format!("tip:{index}")
}

// why write a hash by hand when rust has one? because the rust one is allowed to change between
// versions. these keys live in the db, so if the hash changes everybody gets every old nudge
// again.
/// FNV-1a: a small hash that never changes.
pub fn stable_hash(bytes: impl Iterator<Item = u8>) -> u64 {
    let mut hash = FNV_START;
    for byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}
