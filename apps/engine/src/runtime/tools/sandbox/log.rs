//! CommandLog: the commands a sandbox is running and the ones it ran, for the operator view.

use std::cmp::Reverse;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use chrono::Utc;

use crate::core::clock::elapsed_ms;
use crate::core::types::safety::redact::redact_text;
use crate::core::types::tools::sandbox::SandboxCommand;

/// Running and ended commands. Clones share one log.
#[derive(Debug, Clone, Default)]
pub(super) struct CommandLog {
    /// The commands that ran, newest last, capped at keep.
    recent: Arc<Mutex<VecDeque<SandboxCommand>>>,
    /// Commands running right now.
    running: Arc<Mutex<Vec<SandboxCommand>>>,
    /// Hands out an id per command, so one can be found again when it ends.
    next_id: Arc<AtomicU64>,
    /// Ended commands kept.
    keep: usize,
}

impl CommandLog {
    /// An empty log that keeps the last keep commands.
    pub(super) fn new(keep: usize) -> Self {
        Self {
            keep,
            ..Self::default()
        }
    }

    /// Records a command as started. The guard takes it out again however the call ends.
    pub(super) fn start(
        &self,
        container: Option<String>,
        session: Option<String>,
        command: &str,
    ) -> RunningCommand {
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        lock(&self.running).push(SandboxCommand {
            id,
            at: Utc::now(),
            container,
            session,
            command: redact_text(command),
            exit_code: None,
            duration_ms: None,
        });
        RunningCommand {
            log: self.clone(),
            id,
            started: Instant::now(),
        }
    }

    /// Running commands, then ended ones, newest first.
    pub(super) fn commands(&self) -> Vec<SandboxCommand> {
        let mut commands = lock(&self.running).clone();
        commands.extend(lock(&self.recent).iter().cloned());
        commands.sort_by_key(|command| Reverse(command.id));
        commands
    }

    /// Moves a command from the running list to the recent one, if it is still running.
    fn end(&self, id: u64, exit_code: Option<i32>, duration_ms: u64) {
        let Some(mut command) = self.take_running(id) else {
            return;
        };
        command.exit_code = exit_code;
        command.duration_ms = Some(duration_ms);
        self.push_recent(command);
    }

    /// Takes one command out of the running list, if it is still there.
    fn take_running(&self, id: u64) -> Option<SandboxCommand> {
        let mut running = lock(&self.running);
        let position = running.iter().position(|command| command.id == id)?;
        Some(running.remove(position))
    }

    /// Puts an ended command in the log, dropping the oldest once the log is full.
    fn push_recent(&self, command: SandboxCommand) {
        let mut recent = lock(&self.recent);
        while recent.len() >= self.keep.max(1) {
            recent.pop_front();
        }
        recent.push_back(command);
    }
}

/// Holds one command in the running list until the call that started it is dropped.
pub(super) struct RunningCommand {
    log: CommandLog,
    id: u64,
    started: Instant,
}

impl RunningCommand {
    /// Moves the finished command into the log and ends the guard.
    pub(super) fn ended(self, exit_code: Option<i32>) {
        self.log.end(self.id, exit_code, elapsed_ms(self.started));
    }
}

// rust calls this no matter how the call ends, also when the student cancels in the middle. so a
// command can never hang around as "running" forever.
impl Drop for RunningCommand {
    fn drop(&mut self) {
        // A cancelled call ends here, with no exit status. After ended() this finds nothing.
        self.log.end(self.id, None, elapsed_ms(self.started));
    }
}

/// The guard of a lock, taken back after a panic.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
