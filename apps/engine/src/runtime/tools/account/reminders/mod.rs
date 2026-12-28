//! remind and cancel_reminder: the model sets and drops reminders that come back as notifications.

mod cancel;
mod remind;
pub mod rules;
mod source;

use std::sync::Arc;

use crate::core::traits::reminder::ReminderStore;
use crate::core::types::reminder::Reminder;
use crate::runtime::tools::Built;

pub use cancel::CancelReminderTool;
pub use remind::RemindTool;
pub use rules::RemindRules;
pub use source::ReminderSource;

/// Characters of a reminder id the model sees and sends back.
const SHORT_ID_CHARS: usize = 8;

/// The remind tools and the upcoming source over one store.
pub fn tools(store: &Arc<dyn ReminderStore>, rules: RemindRules) -> Built {
    Built {
        tools: vec![
            Arc::new(RemindTool::new(Arc::clone(store), rules)),
            Arc::new(CancelReminderTool::new(Arc::clone(store))),
        ],
        upcoming: vec![Arc::new(ReminderSource::new(Arc::clone(store)))],
    }
}

/// The id of a reminder as the model sees it.
fn short_id(reminder: &Reminder) -> &str {
    reminder.id.get(..SHORT_ID_CHARS).unwrap_or(&reminder.id)
}
