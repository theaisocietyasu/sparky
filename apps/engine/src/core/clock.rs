//! Measuring how long something took.

use std::time::Instant;

/// Milliseconds since started.
pub fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}
