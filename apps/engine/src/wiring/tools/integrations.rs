//! The integrations built in this process, each behind its own switch in the config.

// an integration can bring two things: tools the model calls, and dates that show up in
// "upcoming". every function below answers the same question: is it on, and do we have what it
// needs? if not its None, and sparky just doesnt have that tool.

use std::sync::Arc;

use super::Registry;
use crate::core::config::Config;
use crate::core::traits::conversation::ConversationStore;
use crate::core::traits::knowledge::discovery::Discovery;
use crate::core::traits::memory::MemoryStore;
use crate::core::traits::nudge::NudgeStore;
use crate::core::traits::reminder::ReminderStore;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::core::traits::trace::TraceSink;
use crate::core::types::nudge::NudgePrefs;
use crate::runtime::tools::account::memory::{self, MemoryRules};
use crate::runtime::tools::account::reminders::{self, RemindRules};
use crate::runtime::tools::account::settings::{self, SettingsStores};
use crate::runtime::tools::account::upcoming::UpcomingTool;
use crate::runtime::tools::account::{canvas, chats};
use crate::runtime::tools::knowledge::{page, papers, wiki};
use crate::runtime::tools::window::DayWindow;
use crate::runtime::tools::{Built, calculate};

/// The per-student stores the account tools read: Canvas links, reminders, and memories with their trace.
#[derive(Default)]
pub(crate) struct Personal {
    /// Canvas calendar feed links.
    pub canvas: Option<Arc<dyn CanvasFeeds>>,
    /// Reminders and notifications.
    pub reminders: Option<Arc<dyn ReminderStore>>,
    /// Memories and the trace their writes report on.
    pub memory: Option<(Arc<dyn MemoryStore>, Arc<dyn TraceSink>)>,
    /// Conversations in the local file, for the chat search.
    pub chats: Option<Arc<dyn ConversationStore>>,
    /// Where read_page suggests the pages it reads.
    pub pages: Option<Arc<dyn Discovery>>,
    /// Nudge settings and their defaults, for the settings tool.
    pub nudges: Option<(Arc<dyn NudgeStore>, NudgePrefs)>,
}

/// Adds every integration that is on. upcoming comes last, because it reads what the others brought.
pub(super) fn add_all(
    config: &Config,
    personal: &Personal,
    registry: &mut Registry,
) -> anyhow::Result<()> {
    let integrations = [
        ("settings", settings_tools(config, personal)),
        ("memory", memory_tools(config, personal)),
        ("reminders", reminder_tools(config, personal)),
        ("canvas", canvas_tools(config, personal)?),
        ("papers", papers_tools(config)?),
        ("search_chats", chat_tools(config, personal)),
        ("calculate", calculate_tools(config)),
        ("read_page", page_tools(config, personal)),
        ("wikipedia", wiki_tools(config)?),
    ];
    for (name, built) in integrations {
        if let Some(built) = built {
            registry.add_built(name, built);
        }
    }
    if let Some(built) = upcoming_tool(config, registry) {
        registry.add_built("upcoming", built);
    }
    Ok(())
}

/// settings and disconnect: check-ins and the Canvas link, changed from the chat.
fn settings_tools(config: &Config, personal: &Personal) -> Option<Built> {
    if !config.settings.enabled {
        return None;
    }
    let canvas = personal.canvas.clone().filter(|_| config.canvas.enabled);
    let (nudges, nudge_defaults) = personal.nudges.clone().unzip();
    let stores = SettingsStores {
        nudges,
        nudge_defaults,
        canvas,
    };
    Some(Built::from(settings::tools(stores)))
}

/// remember and forget_memory.
fn memory_tools(config: &Config, personal: &Personal) -> Option<Built> {
    let (store, trace) = personal.memory.as_ref()?;
    let rules = MemoryRules::new(&config.memory, config.prompt.offset());
    Some(memory::tools(store, trace, rules))
}

/// remind and cancel_reminder.
fn reminder_tools(config: &Config, personal: &Personal) -> Option<Built> {
    let store = personal.reminders.as_ref()?;
    if !config.reminders.enabled {
        return None;
    }
    let rules = RemindRules {
        max_chars: config.reminders.max_chars,
        max_days_ahead: config.reminders.max_days_ahead,
        offset: config.prompt.offset(),
    };
    Some(reminders::tools(store, rules))
}

/// canvas_deadlines, read from the feed links students shared.
fn canvas_tools(config: &Config, personal: &Personal) -> anyhow::Result<Option<Built>> {
    let Some(feeds) = personal.canvas.clone() else {
        return Ok(None);
    };
    if !config.canvas.enabled {
        return Ok(None);
    }
    let built = canvas::tools(&config.canvas, feeds, config.prompt.offset())
        .map_err(|error| anyhow::anyhow!("canvas: {error}"))?;
    Ok(Some(built))
}

/// search_papers.
fn papers_tools(config: &Config) -> anyhow::Result<Option<Built>> {
    if !config.papers.enabled {
        return Ok(None);
    }
    let tools =
        papers::tools(&config.papers).map_err(|error| anyhow::anyhow!("papers: {error}"))?;
    Ok(Some(Built::from(tools)))
}

/// search_chats, over the student's own conversations.
fn chat_tools(config: &Config, personal: &Personal) -> Option<Built> {
    let store = personal.chats.clone()?;
    if !config.chat_search.enabled {
        return None;
    }
    let max_hits = config.chat_search.max_hits;
    Some(Built::from(chats::tools(store, max_hits)))
}

/// calculate.
fn calculate_tools(config: &Config) -> Option<Built> {
    if !config.calculate.enabled {
        return None;
    }
    let offset = config.prompt.offset();
    Some(Built::from(calculate::tools(offset)))
}

/// read_page.
fn page_tools(config: &Config, personal: &Personal) -> Option<Built> {
    if !config.read_page.enabled {
        return None;
    }
    let pages = personal.pages.clone();
    Some(Built::from(page::tools(&config.read_page, pages)))
}

/// wikipedia_lookup.
fn wiki_tools(config: &Config) -> anyhow::Result<Option<Built>> {
    if !config.wikipedia.enabled {
        return Ok(None);
    }
    let tools =
        wiki::tools(&config.wikipedia).map_err(|error| anyhow::anyhow!("wikipedia: {error}"))?;
    Ok(Some(Built::from(tools)))
}

/// upcoming, over the sources the others brought. None when it is off or there is no source.
fn upcoming_tool(config: &Config, registry: &Registry) -> Option<Built> {
    if !config.upcoming.enabled || registry.sources.is_empty() {
        return None;
    }
    let sources = registry.sources.clone();
    let labels: Vec<&str> = sources.iter().map(|source| source.label()).collect();
    tracing::info!(sources = %labels.join(", "), "upcoming sources");
    let window = DayWindow {
        default_days: config.upcoming.default_days,
        max_days: config.upcoming.max_days,
        max_items: config.upcoming.max_items,
    };
    let tool = UpcomingTool::new(sources, window, config.prompt.offset());
    Some(Built {
        tools: vec![Arc::new(tool)],
        upcoming: Vec::new(),
    })
}
