//! Context assembly: fixed order, per-section budgets. History trims first; the rest is kept.

// the context window is a suitcase. everything wants in: rules, tools, memories, old messages,
// tool results, the question. this file decides what gets packed and what stays home.
//
// the rule: some things always go in (system prompt, the question), some have their own max size
// (memory, reply), and history gets whats left. every size here is a guess from the number of
// characters, a real tokenizer would be exact but slower and different for every model.

use crate::core::types::agent::assemble::{Assembled, Budget, Sections};
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::Visibility;
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::memory::MemoryKind;
use crate::core::types::model::tokens::estimate;

// sparky asks a new student a few things about themselves. when does it stop asking? not after
// the first message, that was too early, it learned one thing and gave up. it stops once it knows
// enough facts.
/// Whether fewer fact and preference memories than onboarded_at describe the student.
fn getting_to_know(sections: &Sections<'_>) -> bool {
    let known = sections
        .memory
        .iter()
        .filter(|memory| matches!(memory.kind, MemoryKind::Fact | MemoryKind::Preference))
        .count();
    known < sections.templates.onboarded_at
}

/// The first system message: instructions, who is asking, private-turn rules, and the date.
fn system_block(ctx: &RequestContext, sections: &Sections<'_>) -> String {
    let role_line = if ctx.roles.is_empty() {
        sections
            .templates
            .role_line_no_roles
            .replace("{user}", &ctx.user_id)
    } else {
        sections
            .templates
            .role_line
            .replace("{user}", &ctx.user_id)
            .replace("{roles}", &ctx.roles.join(", "))
    };
    let mut system = format!("{}\n\n{role_line}", sections.system.trim());
    if ctx.visibility == Visibility::Private {
        for rules in private_rules(ctx, sections) {
            let rules = rules.trim();
            if !rules.is_empty() {
                system.push_str("\n\n");
                system.push_str(rules);
            }
        }
    }
    if !sections.date.is_empty() {
        system.push('\n');
        system.push_str(
            &sections
                .templates
                .date_line
                .replace("{date}", sections.date),
        );
    }
    system
}

/// Rule sections added only on a private turn, in prompt order.
fn private_rules<'a>(ctx: &RequestContext, sections: &Sections<'a>) -> [&'a str; 5] {
    let onboarding = if getting_to_know(sections) {
        sections.templates.onboarding_rules
    } else {
        ""
    };
    let widgets = if ctx.widgets {
        sections.templates.widget_rules
    } else {
        ""
    };
    [
        sections.templates.memory_rules,
        sections.templates.discovery_rules,
        sections.templates.proactive_rules,
        onboarding,
        widgets,
    ]
}

/// The capabilities block, when there is one.
fn capabilities_block(sections: &Sections<'_>) -> Option<String> {
    let capabilities = sections.capabilities.trim();
    (!capabilities.is_empty()).then(|| {
        format!(
            "{}\n{capabilities}",
            sections.templates.capabilities_header.trim()
        )
    })
}

/// Builds the message list within budget.
///
/// Order: system, capabilities, memory, history, reply, uploads, input, this turn.
pub fn assemble(ctx: &RequestContext, sections: &Sections<'_>, budget: Budget) -> Assembled {
    let mut messages = Vec::new();
    let cpt = budget.chars_per_token;

    let system = system_block(ctx, sections);
    let mut used = estimate(&system, cpt);
    messages.push(Message::system(system));

    if let Some(block) = capabilities_block(sections) {
        let cost = estimate(&block, cpt);
        if cost <= budget.capabilities {
            used += cost;
            messages.push(Message::system(block));
        }
    }

    let mut memory_used = 0;
    if let Some((block, spent, count)) = memory_block(sections, budget.memory, cpt) {
        used += spent;
        memory_used = count;
        messages.push(Message::system(block));
    }

    let reply = reply_block(ctx, sections, budget.reply, cpt);
    let reply_cost = reply.as_deref().map_or(0, |block| estimate(block, cpt));
    let uploads = (!sections.uploads.is_empty()).then(|| sections.uploads.join("\n\n"));
    used += uploads.as_deref().map_or(0, |block| estimate(block, cpt));
    let input_only = if sections.input.is_empty() {
        0
    } else {
        estimate(sections.input, cpt)
    };
    // History is fitted before this turn's tool results, so a long result is cut rather than
    // the conversation so far. The boot check makes sure both have room.
    // history gets its space before the tool results do. it used to be the other way around and
    // one long search result could push the whole conversation out, so sparky answered with no
    // idea what we were talking about.
    let history_room = budget
        .history
        .min(budget.total.saturating_sub(used + reply_cost + input_only));
    let (history, spent) = history_within(sections.history, history_room, cpt);
    used += spent;
    messages.extend(history);

    let turn_room = budget.total.saturating_sub(used + reply_cost + input_only);
    let turn = fit_turn(
        sections.turn,
        turn_room,
        cpt,
        sections.templates.result_cut_line,
    );
    let turn_cost: usize = turn
        .iter()
        .map(|message| message.estimated_tokens(cpt))
        .sum();

    let input_cost = input_only + turn_cost + reply_cost;

    if let Some(block) = reply {
        messages.push(Message::system(block));
    }

    if let Some(block) = uploads {
        messages.push(Message::system(block));
    }

    if !sections.input.is_empty() {
        messages.push(Message::user_with_images(
            sections.input,
            ctx.images.clone(),
        ));
    }
    used += input_cost;
    messages.extend(turn);

    Assembled {
        messages,
        estimated_tokens: used,
        memory_used,
    }
}

// start from the newest and go back until its full, because the last thing said matters most. the
// summary of the older part goes in first if there is one.
/// Prior turns within budget, keeping the newest, and what they cost.
fn history_within(history: &[Message], budget: usize, cpt: usize) -> (Vec<Message>, usize) {
    let (summary, rest) = match history.split_first() {
        Some((first, rest)) if first.role == Role::Summary => (Some(first), rest),
        _ => (None, history),
    };
    let summary = summary.filter(|message| message.estimated_tokens(cpt) <= budget);
    let mut spent = summary.map_or(0, |message| message.estimated_tokens(cpt));
    let mut kept: Vec<&Message> = Vec::new();
    for memory in rest.iter().rev() {
        let cost = memory.estimated_tokens(cpt);
        if spent + cost > budget {
            break;
        }
        kept.push(memory);
        spent += cost;
    }
    // kept is in reverse right now, so last() is the oldest one we kept. a tool result without
    // the call that asked for it is an error for the model, so drop it.
    while kept
        .last()
        .is_some_and(|message| message.role == Role::Tool)
    {
        if let Some(dropped) = kept.pop() {
            spent -= dropped.estimated_tokens(cpt);
        }
    }
    kept.reverse();
    (summary.into_iter().chain(kept).cloned().collect(), spent)
}

/// The turns of this request within room tokens, cutting tool results over their share.
fn fit_turn(turn: &[Message], room: usize, cpt: usize, cut_line: &str) -> Vec<Message> {
    let mut out = turn.to_vec();
    let cost: usize = out
        .iter()
        .map(|message| message.estimated_tokens(cpt))
        .sum();
    if cost <= room {
        return out;
    }
    let fixed: usize = out
        .iter()
        .filter(|message| message.role != Role::Tool)
        .map(|message| message.estimated_tokens(cpt))
        .sum();
    let mut left = room.saturating_sub(fixed);
    let mut results: Vec<usize> = (0..out.len())
        .filter(|&index| {
            out.get(index)
                .is_some_and(|message| message.role == Role::Tool)
        })
        .collect();
    // sharing space fairly: say we have 900 tokens and results of 100, 500 and 800. a flat 300
    // each wastes 200 on the small one. so go smallest first, let it keep what it needs, and
    // split what it didnt use between the others.
    // 100 fits -> 800 left for two -> 400 and 400
    results.sort_by_key(|&index| {
        out.get(index)
            .map_or(0, |message| message.estimated_tokens(cpt))
    });
    let mut waiting = results.len();
    for i in results {
        let Some(memory) = out.get_mut(i) else {
            continue;
        };
        let share = left / waiting.max(1);
        if memory.estimated_tokens(cpt) > share {
            memory.content = cut(&memory.content, share, cpt, cut_line);
        }
        left = left.saturating_sub(memory.estimated_tokens(cpt));
        waiting -= 1;
    }
    out
}

// always say that we cut something and how much. if we dont, the model thinks it saw everything
// and will tell you "there are only 12 clubs".
/// The head of content that fits tokens, followed by the cut line naming what was left out.
fn cut(content: &str, tokens: usize, cpt: usize, cut_line: &str) -> String {
    let line = |dropped: usize| cut_line.trim().replace("{chars}", &dropped.to_string());
    let reserve = estimate(&line(content.chars().count()), cpt) + 2;
    let room = tokens.saturating_sub(reserve).saturating_mul(cpt.max(1));
    let mut end = 0;
    for (at, ch) in content.char_indices() {
        if at + ch.len_utf8() > room {
            break;
        }
        end = at + ch.len_utf8();
    }
    let head = content.get(..end).unwrap_or_default().trim_end();
    let dropped = content.chars().count() - head.chars().count();
    format!("{head}\n{}", line(dropped))
}

/// The memory section: the header and every memory that fits budget. None when there is no memory.
fn memory_block(
    sections: &Sections<'_>,
    budget: usize,
    cpt: usize,
) -> Option<(String, usize, usize)> {
    if sections.memory.is_empty() {
        return None;
    }
    let mut block = format!("{}\n", sections.templates.memory_header.trim());
    let mut spent = estimate(&block, cpt);
    let mut count = 0;
    for memory in sections.memory {
        let when = match (memory.kind, memory.expires_at) {
            (MemoryKind::Task, Some(due)) => format!("due {}", due.format("%Y-%m-%d")),
            _ => memory.created_at.format("%Y-%m-%d").to_string(),
        };
        // the [id] in front is there so the model can say "forget a1b2" and we know which memory
        // it means.
        let line = format!(
            "- [{}] {}: {} ({when})\n",
            memory.short_id(),
            memory.kind.as_str(),
            memory.content.trim()
        );
        let cost = estimate(&line, cpt);
        if spent + cost > budget {
            break;
        }
        block.push_str(&line);
        spent += cost;
        count += 1;
    }
    Some((block, spent, count))
}

// on discord you can reply to an old message with just "what about friday?". that means nothing
// without the message it points to, so we bring that one along.
/// The message of ours the caller replied to, quoted under its header and cut to budget.
fn reply_block(
    ctx: &RequestContext,
    sections: &Sections<'_>,
    budget: usize,
    cpt: usize,
) -> Option<String> {
    let quoted = ctx.reply_to.as_deref()?.trim();
    if quoted.is_empty() {
        return None;
    }
    let header = sections.templates.reply_header.trim();
    let room = budget.saturating_sub(estimate(header, cpt));
    if room == 0 {
        return None;
    }
    let mut kept = String::new();
    for line in quoted.lines() {
        let candidate = if kept.is_empty() {
            line.to_owned()
        } else {
            format!("{kept}\n{line}")
        };
        if estimate(&candidate, cpt) > room {
            break;
        }
        kept = candidate;
    }
    if kept.is_empty() {
        kept = quoted.chars().take(room.saturating_mul(cpt)).collect();
    }
    Some(format!("{header}\n{kept}"))
}
