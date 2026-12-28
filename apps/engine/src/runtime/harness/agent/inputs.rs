//! What a request loads before its first model call: history and memory.

use super::Agent;
use crate::core::types::agent::AgentError;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::conversation::{Stored, Visibility};
use crate::core::types::trace::TraceEvent;
use crate::runtime::harness::agent::run::Inputs;

/// Estimated tokens of every turn.
fn cost(turns: &[Stored], chars_per_token: usize) -> usize {
    turns
        .iter()
        .map(|stored| stored.message.estimated_tokens(chars_per_token))
        .sum()
}

// walk backwards from the newest turn and keep adding until the budget is full. then move forward
// to the next user message, because history that opens with an answer to a question nobody can
// see is confusing.
/// Where the kept turns start: the newest turns within keep tokens, moved up to a user turn.
fn tail_start(turns: &[Stored], keep: usize, chars_per_token: usize) -> usize {
    let mut spent = 0;
    let mut start = turns.len();
    for (at, stored) in turns.iter().enumerate().rev() {
        let cost = stored.message.estimated_tokens(chars_per_token);
        if spent + cost > keep {
            break;
        }
        spent += cost;
        start = at;
    }
    while turns
        .get(start)
        .is_some_and(|stored| stored.message.role != Role::User)
    {
        start += 1;
    }
    start
}

impl Agent {
    /// The stored history of the conversation, compacted when it overflows its budget.
    pub(super) async fn history(&self, ctx: &RequestContext) -> Result<Vec<Message>, AgentError> {
        let Some(store) = &self.deps.conversations else {
            return Ok(Vec::new());
        };
        let loaded = store
            .load(ctx, self.config.history_turns)
            .await
            .map_err(|error| AgentError::Store(error.to_string()))?;
        Ok(self.compacted(ctx, loaded).await)
    }

    // what do we do when the chat gets too long? easy way is to drop the oldest turns, but then
    // sparky forgets what the whole thing was about. so we squeeze the old part into one short
    // summary and keep the recent part word for word.
    //
    // [1 2 3 4 5 6 7 8] -> [summary of 1-5] [6 7 8]
    //
    // the summary is stored too, so we pay for that model call once and not on every message
    // after.
    /// Replaces older turns with one summary once history is over budget; returns prompt history.
    async fn compacted(&self, ctx: &RequestContext, turns: Vec<Stored>) -> Vec<Message> {
        let Some(compactor) = &self.deps.compactor else {
            return turns.into_iter().map(|stored| stored.message).collect();
        };
        let cpt = self.config.budget.chars_per_token;
        if cost(&turns, cpt) <= self.config.budget.history {
            return turns.into_iter().map(|stored| stored.message).collect();
        }
        let overflow = tail_start(&turns, self.config.history_keep, cpt);
        let Some(covers) = overflow
            .checked_sub(1)
            .and_then(|last| turns.get(last))
            .map(|stored| stored.position)
        else {
            return turns.into_iter().map(|stored| stored.message).collect();
        };
        let replaced: Vec<Message> = turns[..overflow]
            .iter()
            .map(|stored| stored.message.clone())
            .collect();
        self.deps.trace.emit(
            ctx,
            TraceEvent::Compaction {
                turns: replaced.len(),
            },
        );
        let summary = match compactor.compact(ctx, &replaced).await {
            Ok(summary) => summary,
            Err(error) => {
                tracing::warn!(%error, "compaction failed; history is trimmed instead");
                return turns.into_iter().map(|stored| stored.message).collect();
            }
        };
        if let Some(store) = &self.deps.conversations
            && let Err(error) = store.append_summary(ctx, &summary, covers).await
        {
            // The prompt still gets the summary.
            tracing::warn!(%error, "compacted turn was not stored");
        }
        let mut out = Vec::with_capacity(turns.len() - overflow + 1);
        out.push(summary);
        out.extend(
            turns
                .into_iter()
                .skip(overflow)
                .map(|stored| stored.message),
        );
        out
    }

    /// Loads the history and memory of one request.
    pub(super) async fn load(&self, ctx: &RequestContext) -> Result<Inputs, AgentError> {
        let deps = &self.deps;
        let history = self.history(ctx).await?;
        // Memories are personal and reach the prompt only in a private turn.
        // in a public channel anyone can read the answer. if we load memories there sparky could
        // say "since youre failing chem..." in front of everyone. so public turns dont even fetch
        // them, nothing to leak.
        let memory = if ctx.visibility == Visibility::Private {
            match &deps.memory {
                Some(store) => match store.recall(ctx).await {
                    Ok(memories) => memories,
                    Err(error) => {
                        tracing::error!(%error, "memory recall failed; none is recalled");
                        Vec::new()
                    }
                },
                None => Vec::new(),
            }
        } else {
            Vec::new()
        };
        deps.trace.emit(
            ctx,
            TraceEvent::MemoryRecalled {
                count: memory.len(),
            },
        );
        Ok(Inputs {
            history,
            memory,
            uploads: Vec::new(),
        })
    }
}
