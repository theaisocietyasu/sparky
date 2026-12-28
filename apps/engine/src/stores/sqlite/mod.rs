//! Adapters over one SQLite file: conversations, memories, pending actions, Canvas feed links, reminders, nudges and admin changes.
//!
//! Every query binds tenant_id and user_id from the request; only the background workers read across users.

// why sqlite and not postgres? there is one engine and nobody else touches this data. so the
// database is just a file next to it: no server to run, no network in between, and a backup is a
// copy.
// the only real limit is one writer at a time, and we are nowhere near that.

mod admin;
mod backup;
mod canvas;
mod column;
mod confirmation;
mod conversation;
mod health;
mod home;
mod memory;
mod nudge;
mod prune;
mod reminder;
pub mod seal;

use std::path::Path;
use std::str::FromStr;
use std::time::Duration;

use sqlx::SqlitePool;
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};

use self::column::column_error;
use crate::core::types::store::StoreError;

pub use admin::SqliteAdmin;
#[cfg(test)]
pub use backup::backup_once;
pub use backup::{BackupPlan, run_backups};
pub use canvas::SqliteCanvasFeeds;
pub use confirmation::SqliteConfirmations;
pub use conversation::SqliteConversations;
pub use health::SqliteProbe;
pub use memory::{MemoryLimits, SqliteMemory};
pub use nudge::SqliteNudges;
pub use prune::{PrunePlan, run_prunes};
#[cfg(test)]
pub use prune::{Pruned, prune_once};
pub use reminder::{ReminderLimits, SqliteReminders, run_reminders};
pub use seal::Seal;

/// The path of a private database that lives in memory and is gone when it closes.
const IN_MEMORY: &str = "sqlite::memory:";

/// How to open the file.
#[derive(Debug, Clone)]
pub struct StoreOptions {
    /// Path of the file, or sqlite::memory: for a private in-memory database.
    pub path: String,
    /// Pool size.
    pub max_connections: u32,
    /// How long a write waits on a lock.
    pub busy_timeout: Duration,
}

/// One open SQLite file with its migrations applied.
#[derive(Clone)]
pub struct SqliteStore {
    pool: SqlitePool,
}

impl SqliteStore {
    /// Opens or creates the file, creates its parent folder, and runs the embedded migrations.
    pub async fn open(options: &StoreOptions) -> Result<Self, StoreError> {
        let in_memory = options.path == IN_MEMORY;
        let connect = if in_memory {
            SqliteConnectOptions::from_str(IN_MEMORY)?
        } else {
            file_options(&options.path)?
        };
        let connect = connect
            .foreign_keys(true)
            .synchronous(SqliteSynchronous::Normal)
            .busy_timeout(options.busy_timeout);
        // An in-memory database lives in one connection.
        let max_connections = if in_memory {
            1
        } else {
            options.max_connections
        };
        let pool = SqlitePoolOptions::new()
            .max_connections(max_connections)
            .connect_with(connect)
            .await?;
        sqlx::migrate!("./migrations")
            .run(&pool)
            .await
            .map_err(|error| StoreError::Database(error.to_string()))?;
        Ok(Self { pool })
    }

    /// The pool, for the adapters.
    pub fn pool(&self) -> &SqlitePool {
        &self.pool
    }

    /// Conversations in this file.
    pub fn conversations(&self) -> SqliteConversations {
        SqliteConversations::new(self.pool.clone())
    }

    /// Memories in this file, sealed and opened with seal, kept within limits.
    pub fn memory(&self, seal: Seal, limits: MemoryLimits) -> SqliteMemory {
        SqliteMemory::new(self.pool.clone(), seal, limits)
    }

    /// Pending actions in this file.
    pub fn confirmations(&self) -> SqliteConfirmations {
        SqliteConfirmations::new(self.pool.clone())
    }

    /// Canvas calendar feed links in this file, sealed and opened with seal.
    pub fn canvas_feeds(&self, seal: Seal) -> SqliteCanvasFeeds {
        SqliteCanvasFeeds::new(self.pool.clone(), seal)
    }

    /// Reminders and notifications in this file, sealed and opened with seal.
    pub fn reminders(&self, seal: Seal, limits: ReminderLimits) -> SqliteReminders {
        SqliteReminders::new(self.pool.clone(), seal, limits)
    }

    /// Nudges in this file, their text sealed with seal.
    pub fn nudges(&self, seal: Seal) -> SqliteNudges {
        SqliteNudges::new(self.pool.clone(), seal)
    }

    /// Admin changes and held actions in this file.
    pub fn admin(&self) -> SqliteAdmin {
        SqliteAdmin::new(self.pool.clone())
    }

    /// Readiness of this file.
    pub fn probe(&self) -> SqliteProbe {
        SqliteProbe::new(self.pool.clone())
    }
}

/// How to open the database file at path, with its parent folder made first.
fn file_options(path: &str) -> Result<SqliteConnectOptions, StoreError> {
    if let Some(parent) = Path::new(path).parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|error| column_error(&parent.display().to_string(), error))?;
    }
    Ok(SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        // wal = write ahead log. without it a write blocks all the readers, with it they
        // keep reading the old state while somebody writes.
        .journal_mode(SqliteJournalMode::Wal))
}
