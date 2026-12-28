//! remember: writes one memory for the caller.

use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};

use super::rules::{MemoryRules, RememberArgs};
use crate::core::traits::memory::MemoryStore;
use crate::core::traits::tools::Tool;
use crate::core::traits::trace::TraceSink;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{REMEMBER, RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::core::types::trace::TraceEvent;
use crate::runtime::tools::args::parse_args;

/// Writes one memory for the caller.
pub struct RememberTool {
    store: Arc<dyn MemoryStore>,
    trace: Arc<dyn TraceSink>,
    rules: MemoryRules,
}

impl RememberTool {
    /// Writes to store under rules and reports each write on trace.
    pub fn new(store: Arc<dyn MemoryStore>, trace: Arc<dyn TraceSink>, rules: MemoryRules) -> Self {
        Self {
            store,
            trace,
            rules,
        }
    }
}

#[async_trait]
impl Tool for RememberTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: REMEMBER.to_owned(),
            description: "Keep one short line the student stated about themselves for later \
                          conversations: a fact (major, year, campus, clubs), a preference (how \
                          they want answers), or a task: something due, with its date, or \
                          something they plan to do, with no date. Only what they said, never a \
                          guess."
                .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "kind": {"type": "string", "enum": ["fact", "preference", "task"]},
                    "text": {
                        "type": "string",
                        "description": format!("One line, at most {} characters.", self.rules.max_chars)
                    },
                    "due": {"type": "string", "description": "YYYY-MM-DD, for a task that is due on a date."},
                    "sensitive": {"type": "boolean", "description": "Seal it at rest."}
                },
                "required": ["kind", "text"]
            }),
            risk: RiskClass::PrepareWrite,
            private: true,
            sequential: true,
            timeout_secs: None,
        }
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let args: RememberArgs = parse_args(args)?;
        let memory = match self.rules.check(&args) {
            Ok(memory) => memory,
            Err(reason) => return Ok(ToolOutput::text(format!("Not remembered: {reason}."))),
        };
        let stored = self
            .store
            .remember(ctx, &memory)
            .await
            .map_err(ToolError::failed)?;
        self.trace.emit(
            ctx,
            TraceEvent::MemoryWritten {
                memory: stored.kind,
            },
        );
        Ok(ToolOutput::text(format!(
            "Remembered as {}.",
            stored.short_id()
        )))
    }
}
