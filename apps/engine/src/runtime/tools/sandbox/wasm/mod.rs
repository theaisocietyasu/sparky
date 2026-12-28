//! WasmSandbox: runs commands as WebAssembly in a child of the engine, one kept folder per student.

// the container sandbox needs docker, and our pod doesnt have docker. so here is the second way:
// compile bash and python to webassembly and run them inside the engine binary. wasm code cant
// touch anything we dont hand to it, so the sandbox is kind of free.
//
// child       starts the process a command runs in, this is our side
// runner      what that process does, this is the other side
// workspace   the folder of one student

mod child;
pub mod limits;
pub mod runner;
mod workspace;

use std::path::PathBuf;

use async_trait::async_trait;

use self::runner::GUEST_WORK;
use super::output::Bounded;
use super::state::SandboxState;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::sandbox::{
    SandboxCommand, SandboxError, SandboxOutput, SandboxRequest, SandboxSession, validate_command,
    validate_file_name, validate_session_name,
};

pub use limits::WasmLimits;

/// Runs bash and the tools beside it as WebAssembly. Clones share the log and the folder list.
#[derive(Debug, Clone)]
pub struct WasmSandbox {
    limits: WasmLimits,
    /// The program the child runs as, which is this engine.
    program: PathBuf,
    /// A session here is the folder of a student, so everybody has at most one.
    state: SandboxState,
}

impl WasmSandbox {
    /// Builds the sandbox; program is the engine binary the child runs as.
    pub fn new(limits: WasmLimits, program: PathBuf) -> Self {
        Self {
            state: SandboxState::new(limits.max_running, limits.recent_commands),
            limits,
            program,
        }
    }
}

#[async_trait]
impl Sandbox for WasmSandbox {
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
        let workspace = self.open_workspace(ctx).await?;

        let budget = self.limits.timeout.min(ctx.remaining());
        let _slot = self.state.take_slot(budget).await?;
        self.state.note_run(&workspace.name, GUEST_WORK);
        let running = self
            .state
            .start_command(Some(workspace.name), session, &request.command);
        let result = self
            .run_child(&workspace.path, &request.command, budget)
            .await;
        running.ended(result.as_ref().ok().map(Bounded::exit_code));
        Ok(result?.into_output(self.limits.max_output_chars, request.session.clone()))
    }

    fn enabled(&self) -> bool {
        self.state.is_enabled()
    }

    fn set_enabled(&self, on: bool) {
        self.state.set_enabled(on);
    }

    fn converts(&self) -> bool {
        false
    }

    fn sessions(&self) -> Vec<SandboxSession> {
        self.state.sessions()
    }

    fn commands(&self) -> Vec<SandboxCommand> {
        self.state.commands()
    }

    async fn kill(&self, name: &str) -> Result<(), SandboxError> {
        if !self.state.forget(name) {
            return Err(SandboxError::Refused(format!("no workspace named {name}")));
        }
        self.delete_workspace(name).await
    }

    async fn put(
        &self,
        ctx: &RequestContext,
        session: &str,
        name: &str,
        content: &[u8],
    ) -> Result<String, SandboxError> {
        validate_session_name(session)?;
        let file = validate_file_name(name)?;
        let workspace = self.open_workspace(ctx).await?;
        tokio::fs::write(workspace.path.join(&file), content)
            .await
            .map_err(|error| SandboxError::Runtime(format!("could not write {file}: {error}")))?;
        Ok(format!("{GUEST_WORK}/{file}"))
    }
}
