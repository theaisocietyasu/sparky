//! Calls to the container runtime: docker, podman, or whatever the config names.

use std::process::{Output, Stdio};

use tokio::process::Command;

use super::ContainerSandbox;
use crate::core::types::tools::sandbox::SandboxError;

impl ContainerSandbox {
    /// Runs one runtime subcommand to its end, keeping what it printed on standard error.
    pub(super) async fn cli_output(&self, args: &[&str]) -> Result<Output, SandboxError> {
        Command::new(&self.limits.runtime)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .output()
            .await
            .map_err(|error| self.start_error(&error))
    }

    /// Runs one runtime subcommand, failing with what it printed.
    pub(super) async fn run_cli(&self, args: &[&str]) -> Result<(), SandboxError> {
        let output = self.cli_output(args).await?;
        if output.status.success() {
            return Ok(());
        }
        Err(SandboxError::Runtime(format!(
            "{} {} failed: {}",
            self.limits.runtime,
            args.first().copied().unwrap_or_default(),
            String::from_utf8_lossy(&output.stderr).trim()
        )))
    }

    /// The trimmed output of a runtime subcommand, or None when it failed.
    pub(super) async fn read_cli(&self, args: &[&str]) -> Option<String> {
        let output = Command::new(&self.limits.runtime)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .output()
            .await
            .ok()?;
        if !output.status.success() {
            return None;
        }
        Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    /// Whether a container of this name exists and is running.
    pub(super) async fn is_running(&self, name: &str) -> bool {
        let state = self
            .read_cli(&["inspect", "--format", "{{.State.Running}}", name])
            .await;
        state.as_deref() == Some("true")
    }

    /// Removes a container and forgets it. A container that is already gone is fine.
    pub(super) async fn remove(&self, name: &str) {
        if let Err(error) = self.run_cli(&["rm", "--force", name]).await {
            tracing::debug!(%error, container = %name, "sandbox container not removed");
        }
        self.state.forget(name);
    }

    /// The error of a runtime that could not be started at all.
    pub(super) fn start_error(&self, error: &std::io::Error) -> SandboxError {
        SandboxError::Runtime(format!("{} did not start: {error}", self.limits.runtime))
    }
}
