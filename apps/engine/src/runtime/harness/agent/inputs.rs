//! What a request loads before its first model call: history, memories and attached files.

use super::Agent;
use super::run::Inputs;
use crate::core::types::agent::AgentError;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::conversation::{StoredMessage, Visibility};
use crate::core::types::memory::Memory;
use crate::core::types::trace::TraceEvent;

impl Agent {
    /// Loads everything one request starts from.
    pub(super) async fn load_inputs(
        &self,
        ctx: &RequestContext,
        input: &str,
    ) -> Result<Inputs, AgentError> {
        let history = self.load_history(ctx).await?;
        let memory = self.recall_memories(ctx).await;
        self.deps.trace.emit(
            ctx,
            TraceEvent::MemoryRecalled {
                count: memory.len(),
            },
        );
        let uploads = self.open_uploads(ctx, input).await;
        Ok(Inputs {
            history,
            memory,
            uploads,
        })
    }

    // in a public channel anyone can read the answer. if we load memories there sparky could say
    // "since youre failing chem..." in front of everyone. so public turns dont even fetch them,
    // nothing to leak.
    /// What we remember about the caller, on a private turn only. None when recall fails.
    async fn recall_memories(&self, ctx: &RequestContext) -> Vec<Memory> {
        if ctx.visibility != Visibility::Private {
            return Vec::new();
        }
        let Some(store) = &self.deps.memory else {
            return Vec::new();
        };
        match store.recall(ctx).await {
            Ok(memories) => memories,
            Err(error) => {
                tracing::error!(%error, "memory recall failed; none is recalled");
                Vec::new()
            }
        }
    }

    /// The stored history of the conversation, compacted when it overflows its budget.
    pub(super) async fn load_history(
        &self,
        ctx: &RequestContext,
    ) -> Result<Vec<Message>, AgentError> {
        let Some(store) = &self.deps.conversations else {
            return Ok(Vec::new());
        };
        let turns = store
            .load(ctx, self.config.history_turns)
            .await
            .map_err(|error| AgentError::Store(error.to_string()))?;
        Ok(match self.summarize_overflow(ctx, &turns).await {
            Some((summary, covered)) => {
                let recent = turns.into_iter().skip(covered);
                std::iter::once(summary).chain(messages(recent)).collect()
            }
            None => messages(turns).collect(),
        })
    }

    // what do we do when the chat gets too long? easy way is to drop the oldest turns, but then
    // sparky forgets what the whole thing was about. so we squeeze the old part into one short
    // summary and keep the recent part word for word.
    //
    // [1 2 3 4 5 6 7 8] -> [summary of 1-5] [6 7 8]
    //
    // the summary is stored too, so we pay for that model call once and not on every message
    // after.
    /// The summary of the older turns and how many it covers. None when history fits as it is.
    async fn summarize_overflow(
        &self,
        ctx: &RequestContext,
        turns: &[StoredMessage],
    ) -> Option<(Message, usize)> {
        let compactor = self.deps.compactor.as_ref()?;
        let chars_per_token = self.config.budget.chars_per_token;
        if total_tokens(turns, chars_per_token) <= self.config.budget.history {
            return None;
        }
        let covered = tail_start(turns, self.config.history_keep, chars_per_token);
        let last_covered = turns.get(covered.checked_sub(1)?)?.position;
        let older: Vec<Message> = turns[..covered]
            .iter()
            .map(|stored| stored.message.clone())
            .collect();
        self.deps
            .trace
            .emit(ctx, TraceEvent::Compaction { turns: older.len() });
        let summary = match compactor.compact(ctx, &older).await {
            Ok(summary) => summary,
            Err(error) => {
                tracing::warn!(%error, "compaction failed; history is trimmed instead");
                return None;
            }
        };
        if let Some(store) = &self.deps.conversations
            && let Err(error) = store.append_summary(ctx, &summary, last_covered).await
        {
            // The prompt still gets the summary.
            tracing::warn!(%error, "compacted turn was not stored");
        }
        Some((summary, covered))
    }
}

/// The messages of stored turns, in order.
fn messages(turns: impl IntoIterator<Item = StoredMessage>) -> impl Iterator<Item = Message> {
    turns.into_iter().map(|stored| stored.message)
}

/// Estimated tokens of every turn together.
fn total_tokens(turns: &[StoredMessage], chars_per_token: usize) -> usize {
    turns
        .iter()
        .map(|stored| stored.message.estimated_tokens(chars_per_token))
        .sum()
}

// walk backwards from the newest turn and keep adding until the budget is full. then move forward
// to the next user message, because history that opens with an answer to a question nobody can
// see is confusing.
/// Where the kept turns start: the newest turns within keep tokens, moved up to a user turn.
fn tail_start(turns: &[StoredMessage], keep: usize, chars_per_token: usize) -> usize {
    let mut spent = 0;
    let mut start = turns.len();
    for (index, stored) in turns.iter().enumerate().rev() {
        let cost = stored.message.estimated_tokens(chars_per_token);
        if spent + cost > keep {
            break;
        }
        spent += cost;
        start = index;
    }
    while turns
        .get(start)
        .is_some_and(|stored| stored.message.role != Role::User)
    {
        start += 1;
    }
    start
}
