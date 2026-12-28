//! Session containers: starting them, throwing the oldest out, and sweeping up what is left.

// a session is a container we leave running so the files are still there for the next command.
// nice for the student, but every one eats memory, so somebody has to clean up: idle ones, too
// many per student, too many overall, and leftovers from before a restart.

use std::time::Duration;

use super::seal::INSTANCE_LABEL;
use super::{ContainerSandbox, SESSION_PREFIX};
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::sandbox::SandboxError;

/// Removes sessions idle past their budget, forever. Spawned once at wiring.
pub async fn reap_sessions(sandbox: ContainerSandbox, every: Duration) {
    let every = every.max(Duration::from_secs(1));
    loop {
        tokio::time::sleep(every).await;
        sandbox.reap_idle().await;
        sandbox.remove_orphans().await;
    }
}

impl ContainerSandbox {
    /// Starts a session container, or resumes the one already running under this name.
    pub(super) async fn start_session(
        &self,
        ctx: &RequestContext,
        name: &str,
        session: &str,
    ) -> Result<(), SandboxError> {
        if self.is_running(name).await {
            self.state.note_used(name, session);
            return Ok(());
        }
        // A container under this name exists but has stopped; its workspace is already gone.
        self.remove(name).await;
        self.make_room(ctx).await;
        // Registered before it starts, so the orphan sweep never takes a container mid-start.
        self.state.note_used(name, session);

        let seal = self.seal();
        let mut args = vec!["run", "--detach", "--name", name];
        args.extend(seal.iter().map(String::as_str));
        args.extend([self.limits.image.as_str(), "sleep", "infinity"]);
        let output = self.cli_output(&args).await?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        // Another request started the same session between the check and here.
        if output.status.success() || stderr.contains("already in use") {
            self.state.note_used(name, session);
            return Ok(());
        }
        self.state.forget(name);
        Err(SandboxError::Runtime(format!(
            "could not start the session: {}",
            stderr.trim()
        )))
    }

    // at the limit we drop the one nobody touched for the longest time. first your own, so one
    // busy student doesnt throw out everybody else.
    /// Removes a session of the caller, then one of anybody, wherever a limit is reached.
    async fn make_room(&self, ctx: &RequestContext) {
        if let Some(oldest) = self.least_recently_used(ctx) {
            self.remove(&oldest).await;
        }
        if let Some(oldest) = self.least_recently_used_overall() {
            tracing::info!(session = %oldest, "sandbox session cap reached; least recently used removed");
            self.remove(&oldest).await;
        }
    }

    /// The caller's least recently used session, when they already hold the most they may.
    pub(crate) fn least_recently_used(&self, ctx: &RequestContext) -> Option<String> {
        self.state
            .oldest_past(&Self::owner_prefix(ctx), self.limits.max_sessions)
    }

    /// The least recently used session of every caller, when the engine holds the most it may.
    pub(crate) fn least_recently_used_overall(&self) -> Option<String> {
        self.state
            .oldest_past(SESSION_PREFIX, self.limits.max_sessions_total.max(1))
    }

    /// The sessions idle past their budget.
    pub(crate) fn idle_sessions(&self) -> Vec<String> {
        self.state
            .idle_past(Duration::from_secs(self.limits.session_idle_secs))
    }

    /// Removes every session idle past its budget.
    pub async fn reap_idle(&self) {
        for name in self.idle_sessions() {
            tracing::debug!(session = %name, "sandbox session reaped");
            self.remove(&name).await;
        }
    }

    /// Removes every session container of this instance the engine is not tracking.
    pub async fn remove_orphans(&self) {
        let filter = format!("label={INSTANCE_LABEL}={}", self.limits.instance);
        let Some(listed) = self
            .read_cli(&["ps", "--all", "--filter", &filter, "--format", "{{.Names}}"])
            .await
        else {
            return;
        };
        for name in listed.lines().map(str::trim) {
            if !name.starts_with(SESSION_PREFIX) || self.state.is_open(name) {
                continue;
            }
            tracing::info!(session = %name, "orphaned sandbox session removed");
            self.remove(name).await;
        }
    }
}
