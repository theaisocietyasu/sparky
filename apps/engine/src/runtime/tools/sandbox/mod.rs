//! A command in an isolated sandbox: a sealed container, or WebAssembly when there is no docker.

// two ways to run the same thing, both behind the Sandbox trait, so the tool doesnt know which one
// it got. what they share (the switch, the slots, the list of who is in there) is in state.
//
// tool        what the model sees and calls
// state       the bookkeeping both sandboxes need
// log         which commands run right now and which ones ran
// output      reads what a command prints without running out of memory
// container   docker or podman
// wasm        no docker needed

pub(crate) mod container;
mod log;
pub(crate) mod output;
mod state;
mod tool;
pub mod wasm;

pub use container::ContainerSandbox;
pub use container::sessions::reap_sessions;
pub use tool::{SandboxTool, Wording};
pub use wasm::{WasmLimits, WasmSandbox};
