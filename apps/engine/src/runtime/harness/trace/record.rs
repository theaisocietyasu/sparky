//! JSONL trace sink: one file per request, one event per line.

// one file per request, one json line per thing that happened. why files and not a table? you can
// open one, read it top to bottom, and it literally tells you the story of that turn. this is the
// first place to look when sparky says something weird.

use std::fs::{DirEntry, OpenOptions};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use chrono::Utc;
use uuid::Uuid;

use super::{file_name, is_trace};
use crate::core::traits::trace::TraceSink;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::trace::{TraceEvent, TraceRecord};

/// Appends one JSON line per event to a file named for the request id, under the trace dir.
#[derive(Debug)]
pub struct JsonlSink {
    dir: PathBuf,
    /// Stop writing the trace of a request past this many bytes. Zero removes the limit.
    max_file_bytes: u64,
}

impl JsonlSink {
    /// Writes under dir, creating it if missing.
    pub fn new(dir: impl Into<PathBuf>, max_file_bytes: u64) -> std::io::Result<Self> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir)?;
        Ok(Self {
            dir,
            max_file_bytes,
        })
    }

    /// Path of the trace file for a request.
    pub fn path_for(&self, request_id: Uuid) -> PathBuf {
        self.dir.join(file_name(request_id))
    }

    /// Deletes trace files last modified more than older_than ago. Called at boot and hourly.
    pub fn prune(&self, older_than: Duration) -> std::io::Result<usize> {
        let cutoff = SystemTime::now()
            .checked_sub(older_than)
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let mut removed = 0;
        for entry in std::fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            if !is_trace(&path) || !is_older(&entry, cutoff) {
                continue;
            }
            match std::fs::remove_file(&path) {
                Ok(()) => removed += 1,
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "stale trace not removed");
                }
            }
        }
        Ok(removed)
    }

    /// Adds one line to a trace file. Past the size cap, later lines are dropped.
    fn append(&self, path: &Path, line: &str) -> std::io::Result<()> {
        let mut file = OpenOptions::new().create(true).append(true).open(path)?;
        let is_full = self.max_file_bytes > 0 && file.metadata()?.len() >= self.max_file_bytes;
        if is_full {
            return Ok(());
        }
        writeln!(file, "{line}")
    }
}

/// Whether a file was last written before cutoff. One whose time cannot be read is kept.
fn is_older(entry: &DirEntry, cutoff: SystemTime) -> bool {
    let modified = entry.metadata().and_then(|metadata| metadata.modified());
    modified.is_ok_and(|modified| modified < cutoff)
}

// a trace should never be the thing that fills the disk or breaks a turn. so everything here only
// warns when it fails.
impl TraceSink for JsonlSink {
    fn emit(&self, ctx: &RequestContext, event: TraceEvent) {
        if event.is_transient() {
            return;
        }
        let record = TraceRecord {
            request_id: ctx.request_id,
            conversation_id: ctx.conversation_id,
            at: Utc::now(),
            event,
        };
        let line = match serde_json::to_string(&record) {
            Ok(line) => line,
            Err(error) => {
                tracing::warn!(
                    %error,
                    request_id = %ctx.request_id,
                    "trace event would not serialize"
                );
                return;
            }
        };
        let path = self.path_for(ctx.request_id);
        if let Err(error) = self.append(&path, &line) {
            tracing::warn!(%error, path = %path.display(), "trace write failed");
        }
    }
}

/// Discards every event. Used when trace recording is switched off.
#[derive(Debug, Default, Clone, Copy)]
pub struct NullSink;

impl TraceSink for NullSink {
    fn emit(&self, _ctx: &RequestContext, _event: TraceEvent) {}
}
