//! The caller's reminders, as a source of the upcoming tool.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};

use super::short_id;
use crate::core::traits::reminder::ReminderStore;
use crate::core::traits::tools::upcoming::UpcomingSource;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::reminder::Repeat;
use crate::core::types::tools::REMIND;
use crate::core::types::tools::upcoming::UpcomingItem;

/// The caller's reminders, as a source of the upcoming tool.
pub struct ReminderSource {
    store: Arc<dyn ReminderStore>,
}

impl ReminderSource {
    /// Builds the source over the reminder store.
    pub fn new(store: Arc<dyn ReminderStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl UpcomingSource for ReminderSource {
    fn label(&self) -> &'static str {
        "Reminder"
    }

    fn tool(&self) -> &'static str {
        REMIND
    }

    async fn upcoming(
        &self,
        ctx: &RequestContext,
        from: DateTime<Utc>,
        until: DateTime<Utc>,
    ) -> Result<Vec<UpcomingItem>, String> {
        let reminders = self
            .store
            .list(&ctx.tenant_id, &ctx.user_id)
            .await
            .map_err(|error| {
                tracing::error!(%error, "could not list reminders");
                "could not read your reminders".to_owned()
            })?;
        Ok(reminders
            .iter()
            .filter(|reminder| (from..=until).contains(&reminder.due_at))
            .map(|reminder| UpcomingItem {
                at: reminder.due_at,
                all_day: false,
                title: format!("[{}] {}", short_id(reminder), reminder.text),
                detail: (reminder.repeat != Repeat::Once)
                    .then(|| format!("repeats {}", reminder.repeat.as_str())),
                url: None,
            })
            .collect())
    }
}
