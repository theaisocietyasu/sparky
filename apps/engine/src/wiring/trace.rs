//! Where traces go: the JSONL files and whoever listens to a turn live.

use std::sync::Arc;
use std::time::Duration;

use crate::core::config::Config;
use crate::core::traits::trace::TraceSink;
use crate::runtime::harness::trace::{Fanout, JsonlSink, NullSink};

/// How often old traces are looked for.
const PRUNE_EVERY: Duration = Duration::from_hours(1);

/// The sink every run reports to, with its steps worded the way progress is shown.
pub(super) fn trace(config: &Config) -> anyhow::Result<Arc<dyn TraceSink>> {
    let sink = Fanout::new(recorder(config)?).with_style(config.agent.progress_style());
    Ok(Arc::new(sink))
}

/// Where traces are recorded, or a sink dropping them if off. Starts the pruning of old ones.
fn recorder(config: &Config) -> anyhow::Result<Arc<dyn TraceSink>> {
    if !config.trace.enabled {
        tracing::info!("jsonl traces are off");
        return Ok(Arc::new(NullSink));
    }
    let open = || JsonlSink::new(&config.trace.dir, config.trace.max_file_bytes);
    if config.trace.retention_hours > 0 {
        let older_than = Duration::from_hours(config.trace.retention_hours);
        tokio::spawn(prune_traces(open()?, config.trace.dir.clone(), older_than));
    }
    Ok(Arc::new(open()?))
}

/// Removes traces older than older_than, now and then every hour.
async fn prune_traces(sink: JsonlSink, dir: String, older_than: Duration) {
    loop {
        match sink.prune(older_than) {
            Ok(removed) if removed > 0 => tracing::info!(removed, dir, "pruned old traces"),
            Ok(_) => {}
            Err(error) => tracing::warn!(%error, dir, "trace prune failed"),
        }
        tokio::time::sleep(PRUNE_EVERY).await;
    }
}
