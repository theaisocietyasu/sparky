//! WasmLimits: what a wasm run may use, and where its files live.

use std::path::PathBuf;
use std::time::Duration;

use crate::core::config::SandboxSettings;

/// Where the packages, compiled modules and student folders live.
#[derive(Debug, Clone)]
pub struct Folders {
    /// The packages, each file named namespace__name@version.webc.
    pub packages: PathBuf,
    /// Compiled modules, kept across restarts.
    pub cache: PathBuf,
    /// One workspace folder per student.
    pub work: PathBuf,
}

/// The limits a wasm run is held to.
#[derive(Debug, Clone)]
pub struct WasmLimits {
    /// Where things live.
    pub folders: Folders,
    /// Wall-clock budget of one command.
    pub timeout: Duration,
    /// Longest stdout or stderr handed back.
    pub max_output_chars: usize,
    /// Commands running at once across every student.
    pub max_running: usize,
    /// Size a student folder may grow to, in mebibytes.
    pub workspace_mb: u32,
    /// Commands kept for the operator view.
    pub recent_commands: usize,
}

impl From<&SandboxSettings> for WasmLimits {
    fn from(config: &SandboxSettings) -> Self {
        Self {
            folders: Folders {
                packages: PathBuf::from(&config.wasm_packages),
                cache: PathBuf::from(&config.wasm_cache),
                work: PathBuf::from(&config.wasm_work),
            },
            timeout: Duration::from_secs(config.timeout_secs.max(1)),
            max_output_chars: config.max_output_chars,
            max_running: config.max_running,
            workspace_mb: config.workspace_mb,
            recent_commands: config.recent_commands,
        }
    }
}
