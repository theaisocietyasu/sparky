//! The SQLite store through its public adapters, on a private in-memory database.

mod admin;
mod backup;
mod canvas;
mod confirmation;
mod conversation;
mod home;
mod memory;
mod nudge;
mod prune;
mod reminder;
mod seal;

use std::time::Duration;

use chrono::{Offset, Utc};

use crate::core::types::agent::context::RequestContext;
use crate::stores::sqlite::{MemoryLimits, Seal, SqliteStore, StoreOptions};

/// A fresh in-memory store with its migrations applied.
async fn store() -> SqliteStore {
    let options = StoreOptions {
        path: "sqlite::memory:".into(),
        max_connections: 1,
        busy_timeout: Duration::from_secs(1),
    };
    match SqliteStore::open(&options).await {
        Ok(store) => store,
        Err(error) => unreachable!("an in-memory store opens: {error}"),
    }
}

/// A seal over a fixed test key.
fn seal() -> Seal {
    Seal::new(&[7; 32])
}

/// A cap of 3 memories, tasks due within 7 days first, days in UTC.
fn limits() -> MemoryLimits {
    MemoryLimits {
        max_per_user: 3,
        task_soon_days: 7,
        offset: Utc.fix(),
    }
}

/// User 111 in tenant guild.
fn caller() -> RequestContext {
    RequestContext::new("guild", "111", Duration::from_secs(30))
}

/// User 222 in tenant guild.
fn other() -> RequestContext {
    RequestContext::new("guild", "222", Duration::from_secs(30))
}
