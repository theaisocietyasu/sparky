//! Starting the child process a command runs in.

use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::process::Command;

use super::WasmSandbox;
use super::runner::{self, SETUP_FAILED, SHELL, SUBCOMMAND};
use crate::core::text::cut_middle;
use crate::core::types::tools::sandbox::SandboxError;
use crate::runtime::tools::sandbox::output::{Bounded, bounded_input, byte_cap};

/// Longest the first compilation may take.
const WARM_BUDGET: Duration = Duration::from_mins(10);

/// Touches bash, python and grep, so all three are compiled after it.
const WARM_COMMAND: &str = "python3 -c 0 && grep -q . /dev/null; true";

/// Longest setup error handed back.
const MAX_SETUP_ERROR_CHARS: usize = 400;

impl WasmSandbox {
    /// Whether the packages are in place. Then compiles them in the background for the first run.
    pub async fn probe(&self) -> Result<(), SandboxError> {
        let folders = &self.limits.folders;
        self.ensure_shell(&folders.packages).await?;
        for folder in [&folders.cache, &folders.work] {
            tokio::fs::create_dir_all(folder)
                .await
                .map_err(|error| folder_error(folder, &error))?;
        }
        let sandbox = self.clone();
        tokio::spawn(async move { sandbox.warm().await });
        Ok(())
    }

    /// Checks that the folder holds the package that runs every command.
    async fn ensure_shell(&self, packages: &Path) -> Result<(), SandboxError> {
        let mut entries = tokio::fs::read_dir(packages)
            .await
            .map_err(|error| folder_error(packages, &error))?;
        while let Ok(Some(entry)) = entries.next_entry().await {
            if let Some((name, _)) = runner::package_id(&entry.path())
                && name == SHELL
            {
                return Ok(());
            }
        }
        Err(SandboxError::Runtime(format!(
            "no {SHELL} package in {}",
            packages.display()
        )))
    }

    // the first run compiles python to machine code, which takes about a minute. do it once at
    // boot in the background, so no student has to wait for it.
    /// Runs python once in a scratch folder so the first student does not wait for compilation.
    async fn warm(&self) {
        let scratch = self.limits.folders.work.join(".warm");
        if tokio::fs::create_dir_all(&scratch).await.is_err() {
            return;
        }
        let started = Instant::now();
        let result = self.run_child(&scratch, WARM_COMMAND, WARM_BUDGET).await;
        let _ = tokio::fs::remove_dir_all(&scratch).await;
        match result {
            Ok(_) => tracing::info!(secs = started.elapsed().as_secs(), "wasm sandbox compiled"),
            Err(error) => tracing::warn!(%error, "wasm sandbox did not compile"),
        }
    }

    // why a child process if wasm is already safe? because we cant stop wasm code in the middle
    // of a loop, but we can always kill a process.
    /// Runs command in the child over folder, killed when budget runs out.
    pub(super) async fn run_child(
        &self,
        folder: &Path,
        command: &str,
        budget: Duration,
    ) -> Result<Bounded, SandboxError> {
        let cap = byte_cap(self.limits.max_output_chars);
        let mut child = Command::new(&self.program);
        child
            .arg(SUBCOMMAND)
            .arg(&self.limits.folders.packages)
            .arg(&self.limits.folders.cache)
            .arg(folder)
            .arg(cap.to_string())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let input = Some(command.as_bytes().to_vec());
        let output = tokio::time::timeout(budget, bounded_input(child, cap, input))
            .await
            .map_err(|_| SandboxError::Timeout)?
            .map_err(|error| {
                SandboxError::Runtime(format!("the sandbox did not start: {error}"))
            })?;
        if output.exit_code() == SETUP_FAILED {
            let reason = String::from_utf8_lossy(&output.stderr);
            return Err(SandboxError::Runtime(cut_middle(
                reason.trim(),
                MAX_SETUP_ERROR_CHARS,
            )));
        }
        Ok(output)
    }
}

/// The error of a folder that could not be read or made.
fn folder_error(folder: &Path, error: &std::io::Error) -> SandboxError {
    SandboxError::Runtime(format!("{}: {error}", folder.display()))
}
