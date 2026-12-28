//! What happens to the events of a run: written down, read back, and shown live.

mod fanout;
mod read;
mod record;

use std::path::Path;

pub use self::fanout::Fanout;
pub use self::read::JsonlTraces;
pub use self::record::{JsonlSink, NullSink};

/// File name of the trace of one request.
fn file_name(request_id: uuid::Uuid) -> String {
    format!("{request_id}.jsonl")
}

/// Whether a file in the trace dir is a trace.
fn is_trace(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == "jsonl")
}
