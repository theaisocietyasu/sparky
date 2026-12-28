//! search_chats: what the student and Sparky said in earlier private chats.

// memories are the few lines worth keeping, this is everything else. when you say "that
// internship we talked about last month" it searches the old chats by keyword.

use std::fmt::Write as _;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::{Value, json};

use crate::core::traits::conversation::ConversationStore;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::args::require_text;

/// Name of the chat search tool.
pub const SEARCH_CHATS: &str = "search_chats";

/// Searches the caller's earlier private chats.
pub struct ChatSearchTool {
    store: Arc<dyn ConversationStore>,
    max_hits: usize,
}

impl ChatSearchTool {
    /// A search over store returning at most max_hits messages.
    pub fn new(store: Arc<dyn ConversationStore>, max_hits: usize) -> Self {
        Self { store, max_hits }
    }
}

#[async_trait]
impl Tool for ChatSearchTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: SEARCH_CHATS.to_owned(),
            description: "Search what this student and you said in earlier chats. Use it when they \
                          refer to an earlier conversation (last time, that class I mentioned, what \
                          you told me about) or when an earlier chat would help and your memories \
                          do not hold it. Send keywords, not a sentence."
                .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "Keywords to find, such as internship resume Intel."}
                },
                "required": ["query"]
            }),
            risk: RiskClass::ReadAuthenticated,
            private: true,
            sequential: false,
            timeout_secs: None,
        }
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let query = require_text(&args, "query")?;
        let hits = self
            .store
            .search(ctx, query, self.max_hits)
            .await
            .map_err(ToolError::failed)?;
        if hits.is_empty() {
            return Ok(ToolOutput::text(format!(
                "No earlier chat mentions {query}."
            )));
        }
        let mut text = String::new();
        for hit in &hits {
            let who = if hit.role == "user" {
                "They said"
            } else {
                "You said"
            };
            // The time starts with the day, YYYY-MM-DD.
            let day = hit.at.get(..10).unwrap_or(&hit.at);
            let _ = writeln!(text, "{day}, {who}: {}", hit.snippet.trim());
        }
        Ok(ToolOutput::text(text.trim_end()))
    }
}

/// The chat search tool over store.
pub fn tools(store: Arc<dyn ConversationStore>, max_hits: usize) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(ChatSearchTool::new(store, max_hits))]
}
