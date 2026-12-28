//! forget_memory: removes one memory of the caller.

use std::sync::Arc;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::core::traits::memory::MemoryStore;
use crate::core::traits::tools::Tool;
use crate::core::traits::trace::TraceSink;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{FORGET_MEMORY, RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::core::types::trace::TraceEvent;
use crate::runtime::tools::args::{clean_short_id, parse_args};

/// Arguments of forget_memory.
#[derive(Debug, Deserialize)]
struct ForgetArgs {
    id: String,
}

/// Removes one memory of the caller by its short id.
pub struct ForgetMemoryTool {
    store: Arc<dyn MemoryStore>,
    trace: Arc<dyn TraceSink>,
}

impl ForgetMemoryTool {
    /// Removes from store and reports each removal on trace.
    pub fn new(store: Arc<dyn MemoryStore>, trace: Arc<dyn TraceSink>) -> Self {
        Self { store, trace }
    }
}

#[async_trait]
impl Tool for ForgetMemoryTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: FORGET_MEMORY.to_owned(),
            description: "Remove one memory the student asks you to forget, by the short id in \
                          brackets in the memory section."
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
        let args: ForgetArgs = parse_args(args)?;
        let wanted = clean_short_id(&args.id);
        // the model only knows the 8 characters we showed it, so we search in this students own
        // memories. it can never hit somebody elses.
        let memories = self.store.recall(ctx).await.map_err(ToolError::failed)?;
        let found = memories.iter().find(|memory| memory.short_id() == wanted);
        let removed = match found {
            Some(memory) => self
                .store
                .forget(ctx, memory.id)
                .await
                .map_err(ToolError::failed)?,
            None => false,
        };
        if !removed {
            return Ok(ToolOutput::text(format!(
                "No memory {wanted}; nothing was removed."
            )));
        }
        self.trace.emit(ctx, TraceEvent::MemoryForgotten);
        Ok(ToolOutput::text(format!("Forgot {wanted}.")))
    }
}
