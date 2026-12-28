//! The sandbox: the runtime, the sessions it holds, and the way out to the internet.

use super::{ensure, is_blank};
use crate::core::config::{ConfigError, SandboxSettings, WASM_RUNTIME};

/// Rejects a sandbox that could not start or could not hold a session.
pub(super) fn validate(sandbox: &SandboxSettings) -> Result<(), ConfigError> {
    if !sandbox.enabled {
        return Ok(());
    }
    ensure(!is_blank(&sandbox.runtime), "sandbox.runtime is empty")?;
    if sandbox.runtime == WASM_RUNTIME {
        validate_wasm(sandbox)?;
    }
    ensure(
        sandbox.recent_commands > 0,
        "sandbox.recent_commands is 0, which keeps no record of what the agent ran",
    )?;
    ensure(
        sandbox.max_sessions > 0,
        "sandbox.max_sessions is 0, which lets no caller hold a session",
    )?;
    if sandbox.egress {
        validate_egress(sandbox)?;
    }
    Ok(())
}

/// The WebAssembly runtime needs its three folders, and it has no network.
fn validate_wasm(sandbox: &SandboxSettings) -> Result<(), ConfigError> {
    for (key, folder) in [
        ("sandbox.wasm_packages", &sandbox.wasm_packages),
        ("sandbox.wasm_cache", &sandbox.wasm_cache),
        ("sandbox.wasm_work", &sandbox.wasm_work),
    ] {
        ensure(
            !is_blank(folder),
            format!("{key} is empty and sandbox.runtime is wasm"),
        )?;
    }
    ensure(
        !sandbox.egress,
        "sandbox.egress is on and sandbox.runtime is wasm, which has no network",
    )
}

/// The egress proxy needs a network, an image and a name.
fn validate_egress(sandbox: &SandboxSettings) -> Result<(), ConfigError> {
    for (key, value) in [
        ("sandbox.egress_network", &sandbox.egress_network),
        ("sandbox.egress_proxy_image", &sandbox.egress_proxy_image),
        ("sandbox.egress_proxy_name", &sandbox.egress_proxy_name),
    ] {
        ensure(
            !is_blank(value),
            format!("{key} is empty and sandbox.egress is on"),
        )?;
    }
    Ok(())
}
