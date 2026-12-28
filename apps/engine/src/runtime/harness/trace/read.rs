//! Reads the JSONL traces back for the admin pages.

use std::cmp::Reverse;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use uuid::Uuid;

use super::{file_name, is_trace};
use crate::core::traits::trace::TraceReader;
use crate::core::types::admin::TraceSummary;
use crate::core::types::trace::{TraceEvent, TraceRecord};

/// Characters of the user input a summary keeps.
const INPUT_CHARS: usize = 160;

/// Reads the JSONL traces under the trace dir.
#[derive(Debug, Clone)]
pub struct JsonlTraces {
    dir: PathBuf,
}

impl JsonlTraces {
    /// Reads under dir.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Every trace file, the newest first.
    fn newest_files(&self) -> std::io::Result<Vec<PathBuf>> {
        let mut files: Vec<(SystemTime, PathBuf)> = Vec::new();
        for entry in std::fs::read_dir(&self.dir)? {
            let entry = entry?;
            let path = entry.path();
            if !is_trace(&path) {
                continue;
            }
            let modified = entry.metadata().and_then(|metadata| metadata.modified());
            files.push((modified.unwrap_or(SystemTime::UNIX_EPOCH), path));
        }
        files.sort_by_key(|(modified, _)| Reverse(*modified));
        Ok(files.into_iter().map(|(_, path)| path).collect())
    }
}

/// The records of one file; a line that does not parse is skipped.
fn read_records(path: &Path) -> std::io::Result<Vec<TraceRecord>> {
    let text = std::fs::read_to_string(path)?;
    let mut records = Vec::new();
    for line in text.lines() {
        if let Ok(record) = serde_json::from_str(line) {
            records.push(record);
        }
    }
    Ok(records)
}

/// The summary of one trace, or None when it is not of tenant or has no start.
fn summarize(records: &[TraceRecord], tenant: &str) -> Option<TraceSummary> {
    let first = records.first()?;
    let mut summary = start_summary(first)?;
    if summary.tenant_id != tenant {
        return None;
    }
    for record in records {
        match record.event {
            TraceEvent::GuardrailBlocked { .. } => summary.guardrail_blocks += 1,
            TraceEvent::GuardrailRedacted { .. } => summary.guardrail_redactions += 1,
            _ => {}
        }
    }
    if let Some(last) = records.last() {
        add_outcome(&mut summary, &last.event);
    }
    Some(summary)
}

/// Who asked and what, from the first event of a trace. The outcome is still empty.
fn start_summary(first: &TraceRecord) -> Option<TraceSummary> {
    let TraceEvent::RequestStarted {
        input,
        tenant_id,
        user_id,
        trace_id,
    } = &first.event
    else {
        return None;
    };
    Some(TraceSummary {
        request_id: first.request_id.to_string(),
        conversation_id: first.conversation_id.to_string(),
        at: first.at.to_rfc3339(),
        tenant_id: tenant_id.clone(),
        user_id: user_id.clone(),
        input: input.chars().take(INPUT_CHARS).collect(),
        status: None,
        steps: 0,
        tokens: 0,
        duration_ms: 0,
        trace_id: trace_id.clone(),
        phoenix_url: None,
        guardrail_blocks: 0,
        guardrail_redactions: 0,
    })
}

/// How the run ended, when its last event says so. A run that is still going has no outcome.
fn add_outcome(summary: &mut TraceSummary, last: &TraceEvent) {
    let TraceEvent::Completed {
        status,
        steps,
        usage,
        duration_ms,
        ..
    } = last
    else {
        return;
    };
    let status = serde_json::to_value(status).unwrap_or_default();
    summary.status = status.as_str().map(str::to_owned);
    summary.steps = *steps;
    summary.tokens = usage.prompt_tokens.saturating_add(usage.completion_tokens);
    summary.duration_ms = *duration_ms;
}

impl TraceReader for JsonlTraces {
    fn list(&self, tenant: &str, limit: usize) -> std::io::Result<Vec<TraceSummary>> {
        let mut summaries = Vec::new();
        for path in self.newest_files()? {
            if summaries.len() >= limit {
                break;
            }
            match read_records(&path) {
                Ok(records) => summaries.extend(summarize(&records, tenant)),
                Err(error) => tracing::warn!(%error, path = %path.display(), "trace not read"),
            }
        }
        Ok(summaries)
    }

    fn read(&self, tenant: &str, request_id: Uuid) -> std::io::Result<Option<Vec<TraceRecord>>> {
        let path = self.dir.join(file_name(request_id));
        let records = match read_records(&path) {
            Ok(records) => records,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        // a trace of another guild reads as missing.
        if summarize(&records, tenant).is_none() {
            return Ok(None);
        }
        Ok(Some(records))
    }
}
