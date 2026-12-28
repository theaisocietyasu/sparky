//! The SQLite file, its backups, and what is remembered in it.

use super::{ensure, is_blank};
use crate::core::config::{ConfigError, MemorySettings, Store};

/// Rejects a store that cannot open or back up, and a missing or malformed key.
pub(super) fn validate(store: &Store, memory: &MemorySettings) -> Result<(), ConfigError> {
    validate_memory(memory)?;
    ensure(!is_blank(&store.path), "store.path must not be empty")?;
    ensure(
        store.max_connections > 0,
        "store.max_connections must be at least 1",
    )?;
    ensure(
        store.prune_every_hours > 0,
        "store.prune_every_hours must be at least 1",
    )?;
    if !is_blank(&store.backup_dir) {
        validate_backups(store)?;
    }
    memory.decode_key()?;
    Ok(())
}

fn validate_memory(memory: &MemorySettings) -> Result<(), ConfigError> {
    ensure(
        memory.max_per_user > 0,
        "memory.max_per_user must be at least 1",
    )?;
    ensure(memory.max_chars > 0, "memory.max_chars must be at least 1")?;
    ensure(
        memory.request_timeout_secs > 0,
        "memory.request_timeout_secs must be at least 1",
    )?;
    ensure(
        memory.task_soon_days >= 0,
        "memory.task_soon_days must not be negative",
    )
}

fn validate_backups(store: &Store) -> Result<(), ConfigError> {
    ensure(
        store.backups_kept > 0,
        "store.backups_kept must be at least 1 when store.backup_dir is set",
    )?;
    ensure(
        store.backup_every_hours > 0,
        "store.backup_every_hours must be at least 1 when store.backup_dir is set",
    )
}
