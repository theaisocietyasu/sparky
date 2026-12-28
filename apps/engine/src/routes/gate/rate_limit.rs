//! Per-user request limiting for the routes that start an agent run.

// count per user, reset every minute. not the fanciest algorithm (you can squeeze in double
// around the reset), but its 20 lines and stops one person from hogging the gpu.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::http::StatusCode;
use axum::response::Response;

use crate::routes::failure::refuse;

/// How long a window lasts.
const WINDOW: Duration = Duration::from_mins(1);

/// Fixed-window per-user rate limit. A window is a whole minute and resets for everyone at once.
#[derive(Clone)]
pub struct RateLimiter {
    per_min: u32,
    window: Arc<Mutex<Window>>,
}

/// The minute that is running, and how many requests each user sent in it.
struct Window {
    started: Instant,
    counts: HashMap<String, u32>,
}

impl RateLimiter {
    /// Allows per_min requests per user per minute. Zero removes the limit.
    pub fn new(per_min: u32) -> Self {
        Self {
            per_min,
            window: Arc::new(Mutex::new(Window {
                started: Instant::now(),
                counts: HashMap::new(),
            })),
        }
    }

    /// Counts one request from a user, and refuses it with a 429 when they are over the limit.
    pub fn ensure_allowed(&self, user: &str) -> Result<(), Response> {
        if self.allow(user) {
            return Ok(());
        }
        tracing::warn!(user, "rate limited");
        Err(refuse(
            StatusCode::TOO_MANY_REQUESTS,
            "too many requests; wait a minute and ask again",
        ))
    }

    /// Counts one request from a user and says whether it may run.
    pub fn allow(&self, user: &str) -> bool {
        if self.per_min == 0 {
            return true;
        }
        let Ok(mut window) = self.window.lock() else {
            // A poisoned lock opens the limit.
            tracing::error!(
                user,
                "rate limiter lock poisoned; requests are unlimited until restart"
            );
            return true;
        };
        if window.started.elapsed() >= WINDOW {
            window.started = Instant::now();
            window.counts.clear();
        }
        let count = window.counts.entry(user.to_owned()).or_insert(0);
        *count += 1;
        *count <= self.per_min
    }
}

impl fmt::Debug for RateLimiter {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("RateLimiter")
            .field("per_min", &self.per_min)
            .finish_non_exhaustive()
    }
}
