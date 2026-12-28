//! Context assembly: fixed order, per-section budgets. History trims first; the rest is kept.

// the context window is a suitcase. everything wants in: rules, tools, memories, old messages,
// tool results, the question. this file decides what gets packed and what stays home.
//
// the rule: some things always go in (system prompt, the question), some have their own max size
// (memory, reply), and history gets whats left. every size here is a guess from the number of
// characters, a real tokenizer would be exact but slower and different for every model.
//
// what each block says is in blocks.rs, how we cut the long ones is in fit.rs.

use super::blocks::{capabilities_block, memory_block, reply_block, system_block, uploads_block};
use super::fit::{fit_history, fit_turn};
use crate::core::types::agent::assemble::{Assembled, Budget, Sections};
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::Message;
use crate::core::types::model::tokens::estimate;

/// Builds the message list within budget.
///
/// Order: system, capabilities, memory, history, reply, uploads, input, this turn.
pub fn assemble(ctx: &RequestContext, sections: &Sections<'_>, budget: Budget) -> Assembled {
    let chars_per_token = budget.chars_per_token;
    let tokens_of = |text: &str| estimate(text, chars_per_token);
    let mut messages = Vec::new();

    let system = system_block(ctx, sections);
    let mut used = tokens_of(&system);
    messages.push(Message::system(system));

    if let Some(block) = capabilities_block(sections) {
        let cost = tokens_of(&block);
        if cost <= budget.capabilities {
            used += cost;
            messages.push(Message::system(block));
        }
    }

    let mut memory_used = 0;
    if let Some(block) = memory_block(sections, budget.memory, chars_per_token) {
        used += block.tokens;
        memory_used = block.count;
        messages.push(Message::system(block.text));
    }

    // these three go in after the history, but we have to know their size before we can say how
    // much room the history gets.
    let reply = reply_block(ctx, sections, budget.reply, chars_per_token);
    let uploads = uploads_block(sections);
    used += reply.as_deref().map_or(0, tokens_of);
    used += uploads.as_deref().map_or(0, tokens_of);
    if !sections.input.is_empty() {
        used += tokens_of(sections.input);
    }

    // history gets its space before the tool results do. it used to be the other way around and
    // one long search result could push the whole conversation out, so sparky answered with no
    // idea what we were talking about. a long result is cut instead, and the boot check makes
    // sure both have room.
    let history_room = budget.history.min(budget.total.saturating_sub(used));
    let (history, history_cost) = fit_history(sections.history, history_room, chars_per_token);
    used += history_cost;
    messages.extend(history);

    let turn_room = budget.total.saturating_sub(used);
    let cut_line = sections.templates.result_cut_line;
    let turn = fit_turn(sections.turn, turn_room, chars_per_token, cut_line);
    used += total_tokens(&turn, chars_per_token);

    messages.extend(reply.map(Message::system));
    messages.extend(uploads.map(Message::system));
    if !sections.input.is_empty() {
        let images = ctx.images.clone();
        messages.push(Message::user_with_images(sections.input, images));
    }
    messages.extend(turn);

    Assembled {
        messages,
        estimated_tokens: used,
        memory_used,
    }
}

/// Estimated tokens of every message together.
pub(super) fn total_tokens(messages: &[Message], chars_per_token: usize) -> usize {
    messages
        .iter()
        .map(|message| message.estimated_tokens(chars_per_token))
        .sum()
}
