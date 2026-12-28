//! ContainerSandbox: runs commands in a sealed container through the container runtime.

// the model writes code and we run it. so assume the code is evil and think about what it could
// do, then take away one thing after the other. thats what seal is, a long list of things you
// cant do in there.
//
// runtime    calls docker (or podman), everything else goes through here
// seal       the flags that lock a container down
// sessions   containers we keep open between commands, and who cleans them up
// egress     the one way out to the internet, when its switched on

mod egress;
mod runtime;
pub(crate) mod seal;
pub(super) mod sessions;

use std::process::Stdio;
use std::time::Duration;

use async_trait::async_trait;
use tokio::io::AsyncWriteExt;
use tokio::process::{Child, Command};

use super::output::{Bounded, bounded_output, byte_cap};
use super::state::{SandboxState, owner_id};
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::sandbox::{
    Limits, SandboxCommand, SandboxError, SandboxOutput, SandboxRequest, SandboxSession,
    validate_command, validate_file_name, validate_session_name,
};

/// Directory the workspace is mounted at inside the container.
pub const WORKSPACE: &str = "/tmp";

/// Prefix of every session container name.
const SESSION_PREFIX: &str = "sparky-sb-";

/// Runs commands in a container. Clones share the open sessions and the command log.
#[derive(Debug, Clone)]
pub struct ContainerSandbox {
    limits: Limits,
    pub(crate) state: SandboxState,
}

impl Default for ContainerSandbox {
    fn default() -> Self {
        Self::new(Limits::default())
    }
}

impl ContainerSandbox {
    /// Builds the sandbox over its limits.
    pub fn new(limits: Limits) -> Self {
        Self {
            state: SandboxState::new(limits.max_running, limits.recent_commands),
            limits,
        }
    }

    /// The container name a session runs under, scoped to the tenant and user.
    pub fn container_name(ctx: &RequestContext, session: &str) -> String {
        format!("{}{session}", Self::owner_prefix(ctx))
    }

    /// The prefix every session container of one caller shares.
    fn owner_prefix(ctx: &RequestContext) -> String {
        format!("{SESSION_PREFIX}{}-", owner_id(ctx))
    }

    /// Whether the runtime answers, with egress made ready. Called once at boot.
    pub async fn probe(&self) -> Result<(), SandboxError> {
        self.run_cli(&["version"]).await?;
        self.prepare_egress().await
    }

    /// The runtime call for a command that keeps no session: a new container, gone when it ends.
    fn throwaway(&self) -> Command {
        let mut command = Command::new(&self.limits.runtime);
        command.args(self.throwaway_args());
        command
    }

    /// The runtime call for a command in a session, whose container is running after this.
    async fn in_session(
        &self,
        ctx: &RequestContext,
        container: &str,
        session: &str,
    ) -> Result<Command, SandboxError> {
        self.start_session(ctx, container, session).await?;
        self.state.note_run(container, session);
        let mut command = Command::new(&self.limits.runtime);
        command.args(["exec", "--workdir", WORKSPACE, container]);
        Ok(command)
    }

    /// Runs the shell command to its end or to the end of the budget.
    async fn collect(
        &self,
        mut command: Command,
        shell_command: &str,
        budget: Duration,
    ) -> Result<Bounded, SandboxError> {
        // timeout inside the container kills the command; a client timeout leaves the container.
        let budget_secs = budget.as_secs().max(1).to_string();
        command
            .args(["timeout", "-s", "KILL", &budget_secs])
            .args(["sh", "-c", shell_command])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let cap = byte_cap(self.limits.max_output_chars);
        tokio::time::timeout(budget, bounded_output(command, cap))
            .await
            .map_err(|_| SandboxError::Timeout)?
            .map_err(|error| self.start_error(&error))
    }

    /// Starts the shell that writes its standard input to path inside the container.
    fn spawn_writer(&self, container: &str, path: &str) -> Result<Child, SandboxError> {
        Command::new(&self.limits.runtime)
            .args(["exec", "--interactive", "--workdir", WORKSPACE, container])
            // The content goes through standard input, so nothing in it is read as shell.
            .args(["sh", "-c", &format!("cat > {path}")])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|error| self.start_error(&error))
    }
}

#[async_trait]
impl Sandbox for ContainerSandbox {
    async fn run(
        &self,
        ctx: &RequestContext,
        request: &SandboxRequest,
    ) -> Result<SandboxOutput, SandboxError> {
        validate_command(&request.command)?;
        let session = request
            .session
            .as_deref()
            .map(validate_session_name)
            .transpose()?;
        let (command, container) = match &session {
            Some(session) => {
                let name = Self::container_name(ctx, session);
                (self.in_session(ctx, &name, session).await?, Some(name))
            }
            None => (self.throwaway(), None),
        };

        let budget = self.limits.timeout.min(ctx.remaining());
        let _slot = self.state.take_slot(budget).await?;
        let running = self
            .state
            .start_command(container, session, &request.command);
        let result = self.collect(command, &request.command, budget).await;
        running.ended(result.as_ref().ok().map(Bounded::exit_code));
        Ok(result?.into_output(self.limits.max_output_chars, request.session.clone()))
    }

    fn enabled(&self) -> bool {
        self.state.is_enabled()
    }

    fn set_enabled(&self, on: bool) {
        self.state.set_enabled(on);
    }

    fn sessions(&self) -> Vec<SandboxSession> {
        self.state.sessions()
    }

    fn commands(&self) -> Vec<SandboxCommand> {
        self.state.commands()
    }

    async fn kill(&self, name: &str) -> Result<(), SandboxError> {
        if !self.state.is_open(name) {
            return Err(SandboxError::Refused(format!(
                "no session container named {name}"
            )));
        }
        self.remove(name).await;
        Ok(())
    }

    async fn put(
        &self,
        ctx: &RequestContext,
        session: &str,
        name: &str,
        content: &[u8],
    ) -> Result<String, SandboxError> {
        let session = validate_session_name(session)?;
        let file = validate_file_name(name)?;
        let container = Self::container_name(ctx, &session);
        self.start_session(ctx, &container, &session).await?;
        let path = format!("{WORKSPACE}/{file}");
        let write_error = |reason: String| {
            SandboxError::Runtime(format!("could not write {path}: {}", reason.trim()))
        };

        let mut writer = self.spawn_writer(&container, &path)?;
        if let Some(mut stdin) = writer.stdin.take() {
            stdin
                .write_all(content)
                .await
                .map_err(|error| write_error(error.to_string()))?;
            stdin
                .shutdown()
                .await
                .map_err(|error| write_error(error.to_string()))?;
        }
        let budget = self.limits.timeout.min(ctx.remaining());
        let output = tokio::time::timeout(budget, writer.wait_with_output())
            .await
            .map_err(|_| SandboxError::Timeout)?
            .map_err(|error| write_error(error.to_string()))?;
        if !output.status.success() {
            return Err(write_error(
                String::from_utf8_lossy(&output.stderr).into_owned(),
            ));
        }
        Ok(path)
    }
}
