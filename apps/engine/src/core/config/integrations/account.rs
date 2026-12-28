//! Integrations over what belongs to one student: Canvas, upcoming, reminders, chats and settings.

use serde::Deserialize;

/// Default text in place of a Canvas feed link that was saved.
pub const SAVED_LINE: &str = "[my Canvas calendar feed link. Sparky saved it, so Canvas is now linked; tell me it worked and offer to show what is due]";
/// Default text in place of a Canvas feed link that could not be saved.
pub const SAVE_FAILED_LINE: &str = "[my Canvas calendar feed link. Sparky could not save it just now; tell me to paste it again in a minute]";

/// Canvas due dates and events from each student's calendar feed link.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Canvas {
    /// Whether the canvas_deadlines tool and the feed link routes are on.
    pub enabled: bool,
    /// Hosts a feed link may point at.
    pub hosts: Vec<String>,
    /// Budget for one feed request.
    pub timeout_secs: u64,
    /// Largest feed read, in bytes.
    pub max_bytes: usize,
    /// Days ahead a call covers when the model gives none.
    pub default_days: u32,
    /// Most days ahead one call may cover.
    pub max_days: u32,
    /// Most items one call returns to the model.
    pub max_items: usize,
    /// User-Agent header sent with each feed request.
    pub user_agent: String,
    /// What a feed link pasted in chat is replaced with once it is saved.
    pub saved_line: String,
    /// What a feed link pasted in chat is replaced with when it could not be saved.
    pub save_failed_line: String,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            enabled: true,
            hosts: vec!["canvas.asu.edu".into()],
            timeout_secs: 15,
            max_bytes: 2_000_000,
            default_days: 14,
            max_days: 60,
            max_items: 25,
            user_agent: "SparkyAI/1.0 (+https://github.com/theaisocietyasu/sparky)".into(),
            saved_line: SAVED_LINE.into(),
            save_failed_line: SAVE_FAILED_LINE.into(),
        }
    }
}

/// One dated list of the caller's tasks, Canvas due dates and calendar events.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Upcoming {
    /// Whether the upcoming tool is registered when at least one source is.
    pub enabled: bool,
    /// Days ahead a call covers when the model gives none.
    pub default_days: u32,
    /// Most days ahead one call may cover.
    pub max_days: u32,
    /// Most items one call returns to the model.
    pub max_items: usize,
}

impl Default for Upcoming {
    fn default() -> Self {
        Self {
            enabled: true,
            default_days: 7,
            max_days: 30,
            max_items: 30,
        }
    }
}

/// Reminders the student sets with the remind tool, and the notifications they become.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Reminders {
    /// Whether the remind tools, the notification routes and the reminder loop are on.
    pub enabled: bool,
    /// Seconds between checks for due reminders.
    pub tick_secs: u64,
    /// Most reminders one student keeps at once.
    pub max_per_user: usize,
    /// Longest reminder text, in characters.
    pub max_chars: usize,
    /// Most days ahead a reminder may be set.
    pub max_days_ahead: u32,
    /// Days a notification stays after it is made.
    pub keep_days: u32,
    /// Most notifications the web list or one bot poll returns.
    pub list_limit: usize,
}

impl Default for Reminders {
    fn default() -> Self {
        Self {
            enabled: true,
            tick_secs: 30,
            max_per_user: 50,
            max_chars: 200,
            max_days_ahead: 365,
            keep_days: 30,
            list_limit: 50,
        }
    }
}

/// Searching the student's earlier private chats.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct ChatSearch {
    /// Whether the search_chats tool is registered at boot.
    pub enabled: bool,
    /// Most messages one search returns.
    pub max_hits: usize,
}

impl Default for ChatSearch {
    fn default() -> Self {
        Self {
            enabled: true,
            max_hits: 6,
        }
    }
}

/// The settings tools: the student changes check-ins and the Canvas link by asking in chat.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Whether settings and disconnect are registered at boot.
    pub enabled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self { enabled: true }
    }
}
