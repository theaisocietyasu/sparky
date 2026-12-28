//! Sends each event to the trace and to the student who is watching.

use std::sync::Arc;

use crate::core::traits::trace::TraceSink;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::trace::TraceEvent;
use crate::core::types::trace::progress::{Progress, ProgressStyle};

// the same events do two jobs: they get written down for us, and they become the "searching..."
// line the student sees live. fanout = send one event to both.
/// Records every event through the sink beneath it and forwards progress to a watching caller.
pub struct Fanout {
    inner: Arc<dyn TraceSink>,
    style: ProgressStyle,
}

impl Fanout {
    /// Wraps the sink that records the full trace, with the default amount of detail.
    pub fn new(inner: Arc<dyn TraceSink>) -> Self {
        Self {
            inner,
            style: ProgressStyle::default(),
        }
    }

    /// Sets how much detail a forwarded progress line carries.
    #[must_use]
    pub fn with_style(mut self, style: ProgressStyle) -> Self {
        self.style = style;
        self
    }
}

impl TraceSink for Fanout {
    fn emit(&self, ctx: &RequestContext, event: TraceEvent) {
        if let Some(progress_sender) = &ctx.progress
            && let Some(progress) = Progress::of(&event, self.style)
        {
            // A closed receiver means the caller stopped watching.
            let _ = progress_sender.send(progress);
        }
        self.inner.emit(ctx, event);
    }
}
