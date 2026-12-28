//! remind: sets one reminder for the caller.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::Utc;
use serde_json::{Value, json};

use super::rules::{RemindArgs, RemindRules};
use super::short_id;
use crate::core::traits::reminder::ReminderStore;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::reminder::Repeat;
use crate::core::types::tools::{REMIND, RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::args::parse_args;

/// Sets one reminder for the caller.
pub struct RemindTool {
    store: Arc<dyn ReminderStore>,
    rules: RemindRules,
}

impl RemindTool {
    /// Writes to store under rules.
    pub fn new(store: Arc<dyn ReminderStore>, rules: RemindRules) -> Self {
        Self { store, rules }
    }
}

#[async_trait]
impl Tool for RemindTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: REMIND.to_owned(),
            description: "Set a reminder for the student, one they asked for or one you set for a \
                          deadline or plan of theirs. At the time, Sparky sends them a \
                          direct message and a notification on the web. Give either at, a local \
                          date and time, or in_minutes for a time relative to now. Say back the \
                          time it was set for."
                .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "text": {
                        "type": "string",
                        "description": format!("What to remind them of, at most {} characters.", self.rules.max_chars)
                    },
                    "at": {"type": "string", "description": "Local date and time, YYYY-MM-DD HH:MM, 24 hour."},
                    "in_minutes": {"type": "integer", "description": "Minutes from now, instead of at."},
                    "repeat": {"type": "string", "enum": ["once", "daily", "weekly"], "description": "Defaults to once."}
                },
                "required": ["text"]
            }),
            risk: RiskClass::PrepareWrite,
            private: true,
            sequential: true,
            timeout_secs: None,
        }
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: RemindArgs = parse_args(args)?;
        let reminder = match self.rules.check(&args, Utc::now()) {
            Ok(reminder) => reminder,
            Err(reason) => return Ok(refusal(&reason)),
        };
        let stored = self
            .store
            .add(&ctx.tenant_id, &ctx.user_id, &reminder)
            .await
            .map_err(ToolError::failed)?;
        let Some(stored) = stored else {
            return Ok(refusal(
                "the student has the most reminders allowed; cancel one first",
            ));
        };
        let repeat = match stored.repeat {
            Repeat::Once => String::new(),
            other => format!(", repeating {}", other.as_str()),
        };
        Ok(ToolOutput::text(format!(
            "Reminder [{}] set for {}{repeat}.",
            short_id(&stored),
            self.rules.render_time(stored.due_at)
        )))
    }
}

/// A refusal handed back to the model as the tool result.
fn refusal(reason: &str) -> ToolOutput {
    ToolOutput::text(format!("No reminder set: {reason}."))
}
