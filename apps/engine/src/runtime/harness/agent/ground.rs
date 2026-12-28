//! The grounding check: does an answer written without any tool rest on facts that need a look?

// this is the "did you actually look that up?" check.
//
// the problem: small models answer from memory and sound very sure about it. for asu stuff like
// hours and deadlines that is usually wrong. we could write a prompt rule per topic (always
// search dining, always search library...) but that list never ends. so instead one short extra
// model call reads the question and the answer and says if it needed a look.
//
// this file only asks. what happens after a yes is in send_back.rs.

use std::sync::Arc;

use super::task::Task;
use crate::core::types::agent::context::RequestContext;

/// The prompted check and the line that sends a run back to search.
pub struct Grounding {
    task: Task,
    retry_line: Arc<str>,
}

impl Grounding {
    /// Builds the check over its task and the line a run gets when it goes back.
    pub fn new(task: Task, retry_line: impl Into<Arc<str>>) -> Self {
        Self {
            task,
            retry_line: retry_line.into(),
        }
    }

    /// The line a run gets when it goes back. Empty turns the check off.
    pub(super) fn retry_line(&self) -> &str {
        self.retry_line.trim()
    }

    /// Asks whether the reply needs a look. A check that fails lets the answer stand.
    pub(super) async fn wants_look(
        &self,
        ctx: &RequestContext,
        question: &str,
        reply: &str,
    ) -> bool {
        let input = format!("Student: {question}\n\nReply: {reply}");
        match self.task.run(ctx, &input).await {
            Ok(verdict) => needs_look(&verdict),
            Err(error) => {
                tracing::warn!(%error, "grounding check failed; the answer stands");
                false
            }
        }
    }
}

// we asked for one word but models add stars, quotes and whole sentences around it. so skip
// anything thats not a letter and just see how it starts.
/// Whether the check answered that the reply needs a look.
pub fn needs_look(verdict: &str) -> bool {
    verdict
        .trim()
        .trim_start_matches(|character: char| !character.is_ascii_alphabetic())
        .to_ascii_uppercase()
        .starts_with("LOOK")
}
