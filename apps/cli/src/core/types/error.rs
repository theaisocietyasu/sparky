//! Console errors.

/// Runner failures.
#[derive(Debug, thiserror::Error)]
pub enum RunnerError {
    /// The child could not be spawned.
    #[error("spawn `{command}`: {source}")]
    Spawn {
        /// Command line attempted.
        command: String,
        /// OS error.
        source: std::io::Error,
    },
}
