//! The caller's remembered tasks, as a source of the upcoming tool.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use crate::core::traits::memory::MemoryStore;
use crate::core::traits::tools::upcoming::UpcomingSource;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::memory::MemoryKind;
use crate::core::types::tools::REMEMBER;
use crate::core::types::tools::upcoming::UpcomingItem;

/// The caller's remembered tasks, as a source of the upcoming tool.
pub struct MemoryTasks {
    store: Arc<dyn MemoryStore>,
}

impl MemoryTasks {
    /// Builds the source over the memory store.
    pub fn new(store: Arc<dyn MemoryStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl UpcomingSource for MemoryTasks {
    fn label(&self) -> &'static str {
        "Task"
    }

    fn tool(&self) -> &'static str {
        REMEMBER
    }

    async fn upcoming(
        &self,
        ctx: &RequestContext,
        from: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Vec<UpcomingItem>, String> {
        let memories = self.store.recall(ctx).await.map_err(|error| {
            tracing::error!(%error, "could not recall tasks");
            "could not read your reminders".to_owned()
        })?;
        let mut items = Vec::new();
        for memory in memories {
            // A task expires at the end of the day it is due.
            if let Some(due) = memory.expires_at
                && memory.kind == MemoryKind::Task
                && (from..=until).contains(&due)
            {
                items.push(UpcomingItem {
                    at: due,
                    all_day: true,
                    title: memory.content,
                    detail: None,
                    url: None,
                });
            }
        }
        Ok(items)
    }
}
