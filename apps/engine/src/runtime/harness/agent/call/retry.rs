//! How long the loop waits between model retries.

// exponential backoff: wait 1x, 2x, 4x, 8x... up to a cap. if the server is struggling, hitting
// it again right away just makes it worse.

use std::time::Duration;
use uuid::Uuid;

/// Wait before retry: doubles from base_ms, capped at cap_ms, jittered, never past the deadline.
pub fn backoff(
    attempt: u32,
    request_id: Uuid,
    remaining: Duration,
    base_ms: u64,
    cap_ms: u64,
) -> Duration {
    let doubled = base_ms.saturating_mul(1u64 << attempt.min(6)).min(cap_ms);
    // and the jitter: if 20 requests fail at the same moment, they would all come back at the
    // same moment too. so each one shifts its wait a little. we take the shift from the request
    // id instead of a random number, so the same request always waits the same and tests stay
    // predictable.
    let spread = doubled / 4;
    #[allow(clippy::cast_possible_truncation)]
    let offset = (request_id.as_u128() as u64) % spread.max(1);
    Duration::from_millis(doubled - spread / 2 + offset).min(remaining)
}
