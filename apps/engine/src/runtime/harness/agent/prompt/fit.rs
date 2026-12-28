//! Making the long parts of the prompt fit: old turns are dropped, tool results are cut.

use super::assemble::total_tokens;
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::model::tokens::estimate;

// start from the newest and go back until its full, because the last thing said matters most. the
// summary of the older part goes in first if there is one.
/// Prior turns within budget, keeping the newest, and what they cost.
pub(super) fn fit_history(
    history: &[Message],
    budget: usize,
    chars_per_token: usize,
) -> (Vec<Message>, usize) {
    let (summary, turns) = match history.split_first() {
        Some((first, rest)) if first.role == Role::Summary => (Some(first), rest),
        _ => (None, history),
    };
    let summary = summary.filter(|message| message.estimated_tokens(chars_per_token) <= budget);
    let mut spent = summary.map_or(0, |message| message.estimated_tokens(chars_per_token));
    let mut kept: Vec<&Message> = Vec::new();
    for message in turns.iter().rev() {
        let cost = message.estimated_tokens(chars_per_token);
        if spent + cost > budget {
            break;
        }
        kept.push(message);
        spent += cost;
    }
    // kept is in reverse right now, so last() is the oldest one we kept. a tool result without
    // the call that asked for it is an error for the model, so drop it.
    while let Some(oldest) = kept.pop_if(|message| message.role == Role::Tool) {
        spent -= oldest.estimated_tokens(chars_per_token);
    }
    kept.reverse();
    (summary.into_iter().chain(kept).cloned().collect(), spent)
}

/// The turns of this request within room tokens, cutting tool results over their share.
pub(super) fn fit_turn(
    turn: &[Message],
    room: usize,
    chars_per_token: usize,
    cut_line: &str,
) -> Vec<Message> {
    let mut fitted = turn.to_vec();
    if total_tokens(&fitted, chars_per_token) <= room {
        return fitted;
    }
    let mut results: Vec<&mut Message> = Vec::new();
    let mut left = room;
    for message in &mut fitted {
        if message.role == Role::Tool {
            results.push(message);
        } else {
            left = left.saturating_sub(message.estimated_tokens(chars_per_token));
        }
    }
    // sharing space fairly: say we have 900 tokens and results of 100, 500 and 800. a flat 300
    // each wastes 200 on the small one. so go smallest first, let it keep what it needs, and
    // split what it didnt use between the others.
    // 100 fits -> 800 left for two -> 400 and 400
    results.sort_by_key(|result| result.estimated_tokens(chars_per_token));
    let mut waiting = results.len();
    for result in results {
        let share = left / waiting;
        if result.estimated_tokens(chars_per_token) > share {
            result.content = cut_text(&result.content, share, chars_per_token, cut_line);
        }
        left = left.saturating_sub(result.estimated_tokens(chars_per_token));
        waiting -= 1;
    }
    fitted
}

// always say that we cut something and how much. if we dont, the model thinks it saw everything
// and will tell you "there are only 12 clubs".
/// The head of content that fits tokens, followed by the cut line naming what was left out.
fn cut_text(content: &str, tokens: usize, chars_per_token: usize, cut_line: &str) -> String {
    let line = |dropped: usize| cut_line.trim().replace("{chars}", &dropped.to_string());
    let total = content.chars().count();
    let reserve = estimate(&line(total), chars_per_token) + 2;
    let room = tokens
        .saturating_sub(reserve)
        .saturating_mul(chars_per_token.max(1));
    let end = content.floor_char_boundary(room);
    let head = content[..end].trim_end();
    let dropped = total - head.chars().count();
    format!("{head}\n{}", line(dropped))
}
