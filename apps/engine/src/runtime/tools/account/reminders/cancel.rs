//! cancel_reminder: drops one reminder of the caller.

use std::sync::Arc;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::core::traits::reminder::ReminderStore;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{
    CANCEL_REMINDER, RiskClass, ToolDefinition, ToolError, ToolOutput,
};
use crate::runtime::tools::args::{clean_short_id, parse_args};

/// Arguments of cancel_reminder.
#[derive(Debug, Deserialize)]
struct CancelArgs {
    id: String,
}

/// Cancels one reminder of the caller by its short id.
pub struct CancelReminderTool {
    store: Arc<dyn ReminderStore>,
}

impl CancelReminderTool {
    /// Removes from store.
    pub fn new(store: Arc<dyn ReminderStore>) -> Self {
        Self { store }
    }
}

#[async_trait]
impl Tool for CancelReminderTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: CANCEL_REMINDER.to_owned(),
            description: "Cancel one reminder the student asks to drop, by the id in brackets \
                          that remind or upcoming showed."
                .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "id": {"type": "string", "description": "The 8 character id in brackets."}
                },
                "required": ["id"]
            }),
            risk: RiskClass::PrepareWrite,
            private: true,
            sequential: true,
            timeout_secs: None,
        }
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: CancelArgs = parse_args(args)?;
        let wanted = clean_short_id(&args.id);
        let reminders = self
            .store
            .list(&ctx.tenant_id, &ctx.user_id)
            .await
            .map_err(ToolError::failed)?;
        let found = reminders
            .iter()
            .find(|reminder| !wanted.is_empty() && reminder.id.starts_with(&wanted));
        let Some(reminder) = found else {
            return Ok(ToolOutput::text("No reminder has that id."));
        };
        self.store
            .cancel(&ctx.tenant_id, &ctx.user_id, &reminder.id)
            .await
            .map_err(ToolError::failed)?;
        Ok(ToolOutput::text(format!(
            "Cancelled the reminder: {}.",
            reminder.text
        )))
    }
}
