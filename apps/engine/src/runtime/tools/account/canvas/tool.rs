//! canvas_deadlines: what is due, read from the calendar feed of the caller.

use std::fmt::Write as _;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, FixedOffset, Utc};
use serde_json::Value;

use super::ics::parse_ics;
use crate::core::traits::tools::Tool;
use crate::core::traits::tools::canvas::{CanvasCalendar, CanvasFeeds};
use crate::core::traits::tools::upcoming::UpcomingSource;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::Visibility;
use crate::core::types::tools::canvas::CanvasError;
use crate::core::types::tools::upcoming::UpcomingItem;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::window::{DayWindow, item_line};

/// Name the model calls.
const CANVAS_DEADLINES: &str = "canvas_deadlines";

/// The Canvas due dates tool.
pub struct CanvasTool {
    feeds: Arc<dyn CanvasFeeds>,
    calendar: Arc<dyn CanvasCalendar>,
    window: DayWindow,
    offset: FixedOffset,
}

impl CanvasTool {
    /// Builds the tool over the feed links, the feed reader, the window, and the local offset.
    pub fn new(
        feeds: Arc<dyn CanvasFeeds>,
        calendar: Arc<dyn CanvasCalendar>,
        window: DayWindow,
        offset: FixedOffset,
    ) -> Self {
        Self {
            feeds,
            calendar,
            window,
            offset,
        }
    }

    // read fresh each time and thrown away after. we keep the link, never whats behind it.
    /// The caller's feed items from from until until, soonest first.
    async fn read_items(
        &self,
        ctx: &RequestContext,
        from: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Vec<UpcomingItem>, ToolError> {
        let link = self.feeds.load(&ctx.user_id).await.map_err(|error| {
            tracing::error!(%error, "could not read a Canvas feed link");
            ToolError::Failed("could not read your Canvas link".to_owned())
        })?;
        let Some(link) = link else {
            return Err(ToolError::Failed(
                "You have not linked Canvas, so there is nothing to read. Do not call this tool \
                 again in this turn. Ask the student to paste their Canvas Calendar Feed link here \
                 (Canvas, Calendar, then Calendar Feed at the bottom right); it is saved the moment \
                 they send it."
                    .to_owned(),
            ));
        };
        let text = self.calendar.fetch(&link).await.map_err(feed_error)?;
        let mut items = Vec::new();
        for item in parse_ics(&text, self.offset) {
            // Something due today at no hour starts at midnight, and is still due until the next.
            let still_due = if item.all_day {
                item.at + Duration::days(1) > from
            } else {
                item.at >= from
            };
            if still_due && item.at <= until {
                items.push(UpcomingItem {
                    at: item.at,
                    all_day: item.all_day,
                    title: item.title,
                    detail: item.course,
                    url: item.url,
                });
            }
        }
        items.sort_by_key(|item| item.at);
        Ok(items)
    }

    /// The reply: one line per item, at local time.
    fn render(&self, items: &[UpcomingItem], days: u32) -> String {
        if items.is_empty() {
            return format!("Nothing due on Canvas in the next {days} days.");
        }
        let max = self.window.max_items;
        let shown = items.len().min(max);
        let mut text = format!("{shown} Canvas items in the next {days} days:");
        for item in items.iter().take(max) {
            let _ = write!(text, "\n- {}", item_line(item, None, self.offset));
        }
        if items.len() > max {
            let _ = write!(text, "\n{} more not shown.", items.len() - max);
        }
        text
    }
}

#[async_trait]
impl Tool for CanvasTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: CANVAS_DEADLINES.to_owned(),
            description: "List the user's upcoming Canvas assignment due dates and course \
                          events, soonest first, from their Canvas calendar feed. No grades. \
                          Works only in a direct message, once the user has pasted their Canvas \
                          Calendar Feed link in chat."
                .to_owned(),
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
                "Canvas is available only in a direct message with me, not in a server.".to_owned(),
            ));
        }
        let days = self.window.days(&args)?;
        let from = Utc::now();
        let until = from + Duration::days(i64::from(days));
        let items = self.read_items(ctx, from, until).await?;
        Ok(ToolOutput::text(self.render(&items, days)))
    }
}

#[async_trait]
impl UpcomingSource for CanvasTool {
    fn label(&self) -> &'static str {
        "Canvas"
    }

    fn tool(&self) -> &'static str {
        CANVAS_DEADLINES
    }

    async fn upcoming(
        &self,
        ctx: &RequestContext,
        from: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Vec<UpcomingItem>, String> {
        self.read_items(ctx, from, until)
            .await
            .map_err(|error| error.to_string())
    }
}

/// Maps a feed failure to the text the model reads.
fn feed_error(error: CanvasError) -> ToolError {
    match error {
        CanvasError::Refused(401 | 403 | 404) => ToolError::Failed(
            "Canvas no longer accepts the saved calendar feed link. Ask the student to paste their \
             current Calendar Feed link here (Canvas, Calendar, Calendar Feed); it is saved the \
             moment they send it."
                .to_owned(),
        ),
        other => ToolError::failed(other),
    }
}
