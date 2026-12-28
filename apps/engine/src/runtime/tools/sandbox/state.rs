//! SandboxState: the bookkeeping every sandbox needs, whatever it runs commands in.

// is the tool switched on, is there a free slot, who has a session open, which commands ran. the
// container and the wasm sandbox both need exactly this, so it lives here once.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

use super::log::{CommandLog, RunningCommand, lock};
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::sandbox::{SandboxCommand, SandboxError, SandboxSession};

/// What the engine knows about one live session.
#[derive(Debug, Clone)]
pub(super) struct LiveSession {
    /// Name the caller gave it.
    label: String,
    /// When it was started here.
    started: Instant,
    /// When it was last used.
    used: Instant,
    /// Commands run in it.
    runs: u64,
}

impl LiveSession {
    fn new(label: &str) -> Self {
        let now = Instant::now();
        Self {
            label: label.to_owned(),
            started: now,
            used: now,
            runs: 0,
        }
    }
}

/// The switch, the slots, the live sessions and the command log. Clones share all of them.
#[derive(Debug, Clone)]
pub(crate) struct SandboxState {
    /// Whether the tool is offered. An operator turns it off without restarting the engine.
    enabled: Arc<AtomicBool>,
    /// One permit per command allowed to run at once, across every caller.
    slots: Arc<Semaphore>,
    /// The commands running and the ones that ran.
    log: CommandLog,
    /// Session name to what is known about it.
    sessions: Arc<Mutex<HashMap<String, LiveSession>>>,
}

impl SandboxState {
    /// A sandbox that is switched on and empty.
    pub(super) fn new(max_running: usize, recent_commands: usize) -> Self {
        Self {
            enabled: Arc::new(AtomicBool::new(true)),
            slots: Arc::new(Semaphore::new(max_running.max(1))),
            log: CommandLog::new(recent_commands),
            sessions: Arc::default(),
        }
    }

    /// Whether the tool is offered.
    pub(super) fn is_enabled(&self) -> bool {
        self.enabled.load(Ordering::Relaxed)
    }

    /// Turns the tool on or off.
    pub(super) fn set_enabled(&self, on: bool) {
        self.enabled.store(on, Ordering::Relaxed);
    }

    /// Waits up to budget for a free slot. The slot is free again when the permit is dropped.
    pub(super) async fn take_slot(
        &self,
        budget: Duration,
    ) -> Result<OwnedSemaphorePermit, SandboxError> {
        tokio::time::timeout(budget, self.slots.clone().acquire_owned())
            .await
            .map_err(|_| SandboxError::Timeout)?
            .map_err(|_| SandboxError::Runtime("the sandbox is shutting down".into()))
    }

    /// Records a command as started, until the guard is ended or dropped.
    pub(super) fn start_command(
        &self,
        container: Option<String>,
        session: Option<String>,
        command: &str,
    ) -> RunningCommand {
        self.log.start(container, session, command)
    }

    /// Running commands, then ended ones, newest first.
    pub(super) fn commands(&self) -> Vec<SandboxCommand> {
        self.log.commands()
    }

    /// Records a session as used now, starting its entry when this is the first time.
    pub(super) fn note_used(&self, name: &str, label: &str) {
        let mut sessions = lock(&self.sessions);
        let live = sessions
            .entry(name.to_owned())
            .or_insert_with(|| LiveSession::new(label));
        live.used = Instant::now();
    }

    /// Records a session as used now by one more command.
    pub(crate) fn note_run(&self, name: &str, label: &str) {
        self.note_used(name, label);
        if let Some(live) = lock(&self.sessions).get_mut(name) {
            live.runs += 1;
        }
    }

    /// Whether a session of this name is open.
    pub(super) fn is_open(&self, name: &str) -> bool {
        lock(&self.sessions).contains_key(name)
    }

    /// Forgets a session. True when it was open.
    pub(super) fn forget(&self, name: &str) -> bool {
        lock(&self.sessions).remove(name).is_some()
    }

    /// The least recently used session whose name starts with prefix, once max of them are open.
    pub(super) fn oldest_past(&self, prefix: &str, max: usize) -> Option<String> {
        let sessions = lock(&self.sessions);
        let matching = || sessions.iter().filter(|(name, _)| name.starts_with(prefix));
        if matching().count() < max {
            return None;
        }
        matching()
            .min_by_key(|(_, live)| live.used)
            .map(|(name, _)| name.clone())
    }

    /// The sessions nobody used for at least budget.
    pub(super) fn idle_past(&self, budget: Duration) -> Vec<String> {
        lock(&self.sessions)
            .iter()
            .filter(|(_, live)| live.used.elapsed() >= budget)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Every open session, the last used first.
    pub(super) fn sessions(&self) -> Vec<SandboxSession> {
        let mut open: Vec<SandboxSession> = lock(&self.sessions)
            .iter()
            .map(|(name, live)| SandboxSession {
                name: name.clone(),
                session: live.label.clone(),
                age_secs: live.started.elapsed().as_secs(),
                idle_secs: live.used.elapsed().as_secs(),
                runs: live.runs,
            })
            .collect();
        open.sort_by_key(|session| session.idle_secs);
        open
    }
}

// the session name comes from the model, so it could ask for somebody elses. thats why the real
// name is made from who is actually asking, and the worst case is that you find your own stuff.
/// A short id of the caller, scoped to the tenant and user.
pub(super) fn owner_id(ctx: &RequestContext) -> String {
    let mut hasher = DefaultHasher::new();
    (&ctx.tenant_id, &ctx.user_id).hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
