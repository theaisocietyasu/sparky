//! Every store the engine reads: conversations, memories, pending actions, Canvas feed links,
//! reminders and nudges in the SQLite file, beside the platform adapters.

// opens the db and starts the three loops that live next to it: reminders, cleanup, backups.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::platform::Platform;
use crate::core::config::Config;
use crate::core::traits::admin::AdminStore;
use crate::core::traits::conversation::ConversationStore;
use crate::core::traits::health::Probe;
use crate::core::traits::knowledge::discovery::Discovery;
use crate::core::traits::knowledge::query::SourceQueries;
use crate::core::traits::memory::MemoryStore;
use crate::core::traits::nudge::NudgeStore;
use crate::core::traits::reminder::ReminderStore;
use crate::core::traits::safety::confirmation::ConfirmationStore;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::stores::sqlite::{
    BackupPlan, MemoryLimits, PrunePlan, ReminderLimits, Seal, SqliteStore, StoreOptions,
    run_backups, run_prunes, run_reminders,
};

/// Every store the harness, tools and routes read.
pub(super) struct Stores {
    /// Platform search.
    pub queries: Arc<dyn SourceQueries>,
    /// Conversation history.
    pub conversations: Arc<dyn ConversationStore>,
    /// Cross-conversation memories.
    pub memory: Arc<dyn MemoryStore>,
    /// Actions waiting on approval.
    pub confirmations: Arc<dyn ConfirmationStore>,
    /// Canvas calendar feed links, when Canvas is on.
    pub canvas: Option<Arc<dyn CanvasFeeds>>,
    /// Reminders and notifications, when they are on.
    pub reminders: Option<Arc<dyn ReminderStore>>,
    /// Nudges, when reminders and nudges are on.
    pub nudges: Option<Arc<dyn NudgeStore>>,
    /// Admin changes.
    pub admin: Arc<dyn AdminStore>,
    /// Where pages read_page reads are suggested, when read_page.save_pages is on.
    pub discovery: Option<Arc<dyn Discovery>>,
    /// What readiness checks besides the model.
    pub probes: Vec<Arc<dyn Probe>>,
}

/// Opens the SQLite file, starts its background loops, and gathers every store with the platform's.
pub(super) async fn open_stores(config: &Config, platform: Platform) -> anyhow::Result<Stores> {
    let sqlite = open_sqlite(config).await?;
    // Config::validate guarantees the key.
    let seal = Seal::new(&config.memory.decode_key()?);
    let memory_limits = MemoryLimits {
        max_per_user: config.memory.max_per_user,
        task_soon_days: config.memory.task_soon_days,
        offset: config.prompt.offset(),
    };
    let mut stores = Stores {
        queries: platform.queries,
        conversations: Arc::new(sqlite.conversations()),
        memory: Arc::new(sqlite.memory(seal.clone(), memory_limits)),
        confirmations: Arc::new(sqlite.confirmations()),
        canvas: None,
        reminders: None,
        nudges: None,
        admin: Arc::new(sqlite.admin()),
        discovery: platform.discovery,
        probes: vec![platform.probe, Arc::new(sqlite.probe())],
    };
    if config.canvas.enabled {
        stores.canvas = Some(Arc::new(sqlite.canvas_feeds(seal.clone())));
    }
    if config.reminders.enabled {
        stores.reminders = Some(start_reminders(config, &sqlite, seal.clone()));
        if config.nudges.enabled {
            stores.nudges = Some(Arc::new(sqlite.nudges(seal)));
        }
    }
    start_prunes(config, &sqlite);
    start_backups(config, &sqlite);
    tracing::info!(path = %config.store.path, "conversations and memories are in the local store");
    Ok(stores)
}

/// Opens the SQLite file named by the store section and runs its migrations.
async fn open_sqlite(config: &Config) -> anyhow::Result<SqliteStore> {
    let options = StoreOptions {
        path: config.store.path.clone(),
        max_connections: config.store.max_connections,
        busy_timeout: Duration::from_millis(config.store.busy_timeout_ms),
    };
    SqliteStore::open(&options)
        .await
        .map_err(|error| anyhow::anyhow!("store {}: {error}", config.store.path))
}

/// The reminder store, with the loop that turns due reminders into notifications running over it.
fn start_reminders(config: &Config, sqlite: &SqliteStore, seal: Seal) -> Arc<dyn ReminderStore> {
    let limits = ReminderLimits {
        max_per_user: config.reminders.max_per_user,
        keep_days: config.reminders.keep_days,
    };
    let every = Duration::from_secs(config.reminders.tick_secs);
    let reminders = Arc::new(sqlite.reminders(seal, limits));
    tokio::spawn(run_reminders(Arc::clone(&reminders), every));
    reminders
}

/// Starts the loop that removes what is too old to keep.
fn start_prunes(config: &Config, sqlite: &SqliteStore) {
    let idle_days = config.store.conversation_idle_days;
    let plan = PrunePlan {
        every: Duration::from_hours(config.store.prune_every_hours),
        idle_days: (idle_days > 0).then_some(idle_days),
    };
    tokio::spawn(run_prunes(sqlite.pool().clone(), plan));
}

/// Starts the loop that copies the file, when a backup folder is set.
fn start_backups(config: &Config, sqlite: &SqliteStore) {
    let folder = config.store.backup_dir.trim();
    if folder.is_empty() {
        return;
    }
    let plan = BackupPlan {
        dir: PathBuf::from(folder),
        every: Duration::from_hours(config.store.backup_every_hours),
        kept: config.store.backups_kept,
    };
    tokio::spawn(run_backups(sqlite.pool().clone(), plan));
}
