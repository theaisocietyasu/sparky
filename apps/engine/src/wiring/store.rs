//! Store composition: conversations, memories, pending actions, Canvas feed links, reminders and nudges in the SQLite file, beside the platform adapters.

// opens the db and starts the three loops that live next to it: reminders, cleanup, backups.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::Stores;
use super::platform::Platform;
use crate::core::config::Config;
use crate::stores::sqlite::{
    BackupPlan, MemoryLimits, PrunePlan, ReminderLimits, Seal, SqliteStore, StoreOptions,
    run_backups, run_prunes, run_reminders,
};

/// Opens the SQLite file named by the store section and runs its migrations.
pub(super) async fn open(config: &Config) -> anyhow::Result<SqliteStore> {
    let options = StoreOptions {
        path: config.store.path.clone(),
        max_connections: config.store.max_connections,
        busy_timeout: Duration::from_millis(config.store.busy_timeout_ms),
    };
    SqliteStore::open(&options)
        .await
        .map_err(|error| anyhow::anyhow!("store {}: {error}", config.store.path))
}

/// The seal over the memory key. Config::validate guarantees the key.
pub(super) fn seal(config: &Config) -> anyhow::Result<Seal> {
    let key = config.memory.bytes()?;
    Ok(Seal::new(&key))
}

/// Opens the SQLite file, starts its background loops, and gathers every store with the platform's.
pub(super) async fn stores(config: &Config, platform: Platform) -> anyhow::Result<Stores> {
    let store = open(config).await?;
    let limits = MemoryLimits {
        max_per_user: config.memory.max_per_user,
        task_soon_days: config.memory.task_soon_days,
        utc_offset_hours: config.prompt.utc_offset_hours,
    };
    let mut stores = Stores {
        queries: platform.queries,
        conversations: Arc::new(store.conversations()),
        memory: Arc::new(store.memory(seal(config)?, limits)),
        confirmations: Arc::new(store.confirmations()),
        canvas: None,
        reminders: None,
        nudges: None,
        admin: Some(Arc::new(store.admin())),
        discovery: platform.discovery,
        probes: vec![platform.probe, Arc::new(store.probe())],
    };
    if config.canvas.enabled {
        stores.canvas = Some(Arc::new(store.canvas_feeds(seal(config)?)));
    }
    if config.reminders.enabled {
        let limits = ReminderLimits {
            max_per_user: config.reminders.max_per_user,
            keep_days: config.reminders.keep_days,
        };
        let reminders = Arc::new(store.reminders(seal(config)?, limits));
        tokio::spawn(run_reminders(
            Arc::clone(&reminders),
            Duration::from_secs(config.reminders.tick_secs),
        ));
        stores.reminders = Some(reminders);
        if config.nudges.enabled {
            stores.nudges = Some(Arc::new(store.nudges(seal(config)?)));
        }
    }
    let prune = PrunePlan {
        every: Duration::from_secs(config.store.prune_every_hours * 3600),
        idle_days: (config.store.conversation_idle_days > 0)
            .then_some(config.store.conversation_idle_days),
    };
    tokio::spawn(run_prunes(store.pool().clone(), prune));
    let dir = config.store.backup_dir.trim();
    if !dir.is_empty() {
        let plan = BackupPlan {
            dir: PathBuf::from(dir),
            every: Duration::from_secs(config.store.backup_every_hours * 3600),
            kept: config.store.backups_kept,
        };
        tokio::spawn(run_backups(store.pool().clone(), plan));
    }
    tracing::info!(path = %config.store.path, "conversations and memories are in the local store");
    Ok(stores)
}
