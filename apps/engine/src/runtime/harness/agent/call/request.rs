//! What one model call sends, and the copy of it a trace may show.

use std::collections::HashSet;

use super::attempt::ModelCall;
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::model::ModelRequest;
use crate::core::types::safety::redact::masked;
use crate::core::types::tools::RiskClass;
use crate::runtime::harness::agent::Agent;

impl Agent {
    /// The request for one attempt: no tools when only an answer is wanted, fewer tokens without thinking.
    pub(super) fn model_request(&self, call: &ModelCall<'_>) -> ModelRequest {
        ModelRequest {
            messages: call.messages.to_vec(),
            tools: if call.answer_only {
                Vec::new()
            } else {
                self.deps.tools.definitions_for(call.ctx.visibility)
            },
            max_tokens: if call.thinking.on {
                self.config.max_tokens
            } else {
                self.config.max_tokens_without_thinking
            },
            temperature: self.config.temperature,
            thinking: call.thinking.on,
        }
    }

    // same rule as with tool results: the trace shows the prompt, and the prompt can hold a
    // students private data, so we mask that part before writing it down.
    /// The prompt as a span records it: a tool turn answering an authenticated call is masked.
    pub(super) fn traced_messages(&self, messages: &[Message]) -> Vec<Message> {
        let private_calls: HashSet<&str> = messages
            .iter()
            .flat_map(|message| &message.tool_calls)
            .filter(|call| self.reads_signed_in_account(&call.name))
            .map(|call| call.id.as_str())
            .collect();
        let mut traced = messages.to_vec();
        for message in &mut traced {
            let answers_private_call = message.role == Role::Tool
                && message
                    .tool_call_id
                    .as_deref()
                    .is_some_and(|id| private_calls.contains(id));
            if answers_private_call {
                message.content = masked(&message.content);
            }
        }
        traced
    }

    /// Whether a tool reads data only the signed-in caller may see.
    fn reads_signed_in_account(&self, tool: &str) -> bool {
        self.deps
            .tools
            .get(tool)
            .is_some_and(|tool| tool.definition().risk == RiskClass::ReadAuthenticated)
    }
}
