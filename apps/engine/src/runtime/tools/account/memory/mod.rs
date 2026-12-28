//! remember and forget_memory: the model keeps and drops what a student states about themselves.

// long term memory, but honest about it: its just short lines of text that get pasted into the
// prompt next time. the model decides what to keep, and the rules here decide what its allowed to
// keep.

mod forget;
mod remember;
mod rules;
mod tasks;

use std::sync::Arc;

use crate::core::traits::memory::MemoryStore;
use crate::core::traits::trace::TraceSink;
use crate::runtime::tools::Built;

pub use forget::ForgetMemoryTool;
pub use remember::RememberTool;
pub use rules::MemoryRules;
pub use tasks::MemoryTasks;

/// Both memory tools and the tasks source over one store.
pub fn tools(
    store: &Arc<dyn MemoryStore>,
    trace: &Arc<dyn TraceSink>,
    rules: MemoryRules,
) -> Built {
    let remember = RememberTool::new(Arc::clone(store), Arc::clone(trace), rules);
    let forget = ForgetMemoryTool::new(Arc::clone(store), Arc::clone(trace));
    Built {
        tools: vec![Arc::new(remember), Arc::new(forget)],
        upcoming: vec![Arc::new(MemoryTasks::new(Arc::clone(store)))],
    }
}
