//! upcoming: the caller's tasks, Canvas due dates and calendar events in one dated list.

// "whats this week?" has its answer in three places: reminders, tasks, canvas. why one tool and
// not three calls? then the model has to remember to ask all of them. this way anything that
// has dates implements UpcomingSource and shows up here on its own.

use std::fmt::Write as _;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, FixedOffset, Utc};
use futures::future::join_all;
use serde_json::Value;

use crate::core::traits::tools::Tool;
use crate::core::traits::tools::upcoming::UpcomingSource;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::Visibility;
use crate::core::types::tools::upcoming::UpcomingItem;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::window::{DayWindow, item_line};

/// Name the model calls.
pub const UPCOMING: &str = "upcoming";

/// One item and the label of the source it came from.
struct SourcedItem {
    source: &'static str,
    item: UpcomingItem,
}

/// The upcoming tool over every source the engine registered.
pub struct UpcomingTool {
    sources: Vec<Arc<dyn UpcomingSource>>,
    window: DayWindow,
    offset: FixedOffset,
}

impl UpcomingTool {
    /// Builds the tool over the sources, the window, and the offset dates are shown at.
    pub fn new(
        sources: Vec<Arc<dyn UpcomingSource>>,
        window: DayWindow,
        offset: FixedOffset,
    ) -> Self {
        Self {
            sources,
            window,
            offset,
        }
    }

    /// Asks every source at once. What each one gave, and why the others gave nothing.
    async fn read_sources(
        &self,
        ctx: &RequestContext,
        from: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> (Vec<SourcedItem>, Vec<String>) {
        let budget = ctx.remaining();
        // ask everybody at the same time. total wait = the slowest one, not the sum.
        let reads = self.sources.iter().map(|source| async move {
            let read = tokio::time::timeout(budget, source.upcoming(ctx, from, until)).await;
            let read = read.unwrap_or_else(|_| Err("did not answer in time".to_owned()));
            (source.label(), read)
        });
        let mut items = Vec::new();
        let mut missing = Vec::new();
        for (source, read) in join_all(reads).await {
            match read {
                Ok(found) => {
                    items.extend(found.into_iter().map(|item| SourcedItem { source, item }));
                }
                // canvas is down? still show the rest, but say that canvas is missing. an empty
                // list and a broken list look the same if you dont.
                Err(reason) => missing.push(format!("{source}: {reason}")),
            }
        }
        items.sort_by_key(|sourced| sourced.item.at);
        (items, missing)
    }

    /// The reply: one line per item at local time, then one line per source that gave nothing.
    fn render(&self, items: &[SourcedItem], missing: &[String], days: u32) -> String {
        let max = self.window.max_items;
        let mut text = if items.is_empty() {
            format!("Nothing coming up in the next {days} days.")
        } else {
            format!("{} items in the next {days} days:", items.len().min(max))
        };
        for SourcedItem { source, item } in items.iter().take(max) {
            let line = item_line(item, Some(source), self.offset);
            let _ = write!(text, "\n- {line}");
        }
        if items.len() > max {
            let _ = write!(text, "\n{} more not shown.", items.len() - max);
        }
        for reason in missing {
            let _ = write!(text, "\nNot included: {reason}");
        }
        text
    }
}

#[async_trait]
impl Tool for UpcomingTool {
    fn definition(&self) -> ToolDefinition {
        let names: Vec<&str> = self.sources.iter().map(|source| source.label()).collect();
        ToolDefinition {
            name: UPCOMING.to_owned(),
            description: format!(
                "List what the user has coming up, soonest first, in one call: {}. Use it for \
                 what is due or what is on this week. Works only in a direct message.",
                names.join(", ")
            ),
            parameters: self.window.schema(),
            risk: RiskClass::ReadAuthenticated,
            private: true,
            sequential: false,
            timeout_secs: None,
        }
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        if ctx.visibility != Visibility::Private {
            return Err(ToolError::Failed(
                "What is coming up is available only in a direct message with me.".to_owned(),
            ));
        }
        let days = self.window.days(&args)?;
        let from = Utc::now();
        let until = from + Duration::days(i64::from(days));
        let (items, missing) = self.read_sources(ctx, from, until).await;
        Ok(ToolOutput::text(self.render(&items, &missing, days)))
    }
}
