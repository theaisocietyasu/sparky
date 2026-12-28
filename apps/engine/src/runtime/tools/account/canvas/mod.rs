//! Canvas: the caller's upcoming due dates and events from their calendar feed, in a direct message only.

// why the calendar feed and not the real canvas api? the api needs a token that can do everything
// the student can. the feed is a read only link with due dates in it. less power, but we also
// cant break or leak anything important with it.

pub mod client;
pub mod ics;
mod tool;

use std::sync::Arc;
use std::time::Duration;

use chrono::FixedOffset;

use self::client::FeedClient;
use crate::core::config::Canvas as CanvasConfig;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::runtime::tools::Built;
use crate::runtime::tools::window::DayWindow;

pub use tool::CanvasTool;

/// The Canvas tool over the feed link store, with a feed client built from the settings.
pub fn tools(
    config: &CanvasConfig,
    feeds: Arc<dyn CanvasFeeds>,
    offset: FixedOffset,
) -> Result<Built, String> {
    let timeout = Duration::from_secs(config.timeout_secs);
    let calendar = FeedClient::new(timeout, config.max_bytes, &config.user_agent)
        .map_err(|error| error.to_string())?;
    let window = DayWindow {
        default_days: config.default_days,
        max_days: config.max_days,
        max_items: config.max_items,
    };
    // One tool, registered twice: the model calls it, and upcoming reads the same dates.
    let tool = Arc::new(CanvasTool::new(feeds, Arc::new(calendar), window, offset));
    Ok(Built {
        tools: vec![tool.clone()],
        upcoming: vec![tool],
    })
}
