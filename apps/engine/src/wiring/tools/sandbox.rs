//! Where run_sandbox runs its code: a container per session, or a WebAssembly child of this binary.

use std::env;
use std::sync::Arc;
use std::time::Duration;

use crate::core::config::{Config, WASM_RUNTIME};
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::types::tools::sandbox::Limits;
use crate::runtime::tools::sandbox::{ContainerSandbox, WasmLimits, WasmSandbox, reap_sessions};

/// The sandbox, when it is enabled and its runtime answers. Starts the session sweeper.
pub(in crate::wiring) async fn sandbox(
    config: &Config,
) -> anyhow::Result<Option<Arc<dyn Sandbox>>> {
    if !config.sandbox.enabled {
        return Ok(None);
    }
    if config.sandbox.runtime == WASM_RUNTIME {
        wasm_sandbox(config).await
    } else {
        container_sandbox(config).await
    }
}

/// The container sandbox, when its runtime answers.
async fn container_sandbox(config: &Config) -> anyhow::Result<Option<Arc<dyn Sandbox>>> {
    let sandbox = ContainerSandbox::new(Limits::from(&config.sandbox));
    if let Err(error) = sandbox.probe().await {
        if config.sandbox.required {
            anyhow::bail!(
                "sandbox.enabled is on but the container runtime is unreachable: {error}. \
                 Give the engine a runtime, or set sandbox.required = false to run without it."
            );
        }
        tracing::warn!(%error, "the container runtime is unreachable; run_sandbox is not offered");
        return Ok(None);
    }
    // The sweep interval is the idle budget: a session lives at most twice it.
    let every = Duration::from_secs(config.sandbox.session_idle_secs.max(1));
    // Session containers a previous engine left running are nobody's to reap but this one's.
    sandbox.remove_orphans().await;
    tokio::spawn(reap_sessions(sandbox.clone(), every));
    Ok(Some(Arc::new(sandbox)))
}

/// The wasm sandbox, when its packages are in place. The child it runs is this engine binary.
async fn wasm_sandbox(config: &Config) -> anyhow::Result<Option<Arc<dyn Sandbox>>> {
    let program = env::current_exe()?;
    let sandbox = WasmSandbox::new(WasmLimits::from(&config.sandbox), program);
    if let Err(error) = sandbox.probe().await {
        if config.sandbox.required {
            anyhow::bail!(
                "sandbox.runtime is wasm but its packages are missing: {error}. \
                 Put them in sandbox.wasm_packages, or set sandbox.required = false."
            );
        }
        tracing::warn!(%error, "the wasm packages are missing; run_sandbox is not offered");
        return Ok(None);
    }
    Ok(Some(Arc::new(sandbox)))
}
