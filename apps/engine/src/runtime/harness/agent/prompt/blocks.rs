//! What each block of the prompt says: system, capabilities, memory, the quoted reply, uploads.

use crate::core::types::agent::assemble::Sections;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::Visibility;
use crate::core::types::memory::{Memory, MemoryKind};
use crate::core::types::model::tokens::estimate;

/// The memory section: its text, what it costs, and how many memories fit.
pub(super) struct MemoryBlock {
    pub(super) text: String,
    pub(super) tokens: usize,
    pub(super) count: usize,
}

/// The first system message: instructions, who is asking, private-turn rules, and the date.
pub(super) fn system_block(ctx: &RequestContext, sections: &Sections<'_>) -> String {
    let templates = &sections.templates;
    let role_line = if ctx.roles.is_empty() {
        templates.role_line_no_roles.replace("{user}", &ctx.user_id)
    } else {
        templates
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
        system.push_str(&templates.date_line.replace("{date}", sections.date));
    }
    system
}

/// Rule sections added only on a private turn, in prompt order.
fn private_rules<'a>(ctx: &RequestContext, sections: &Sections<'a>) -> [&'a str; 5] {
    let templates = &sections.templates;
    let onboarding = if is_new_student(sections) {
        templates.onboarding_rules
    } else {
        ""
    };
    let widgets = if ctx.widgets {
        templates.widget_rules
    } else {
        ""
    };
    [
        templates.memory_rules,
        templates.discovery_rules,
        templates.proactive_rules,
        onboarding,
        widgets,
    ]
}

// sparky asks a new student a few things about themselves. when does it stop asking? not after
// the first message, that was too early, it learned one thing and gave up. it stops once it knows
// enough facts.
/// Whether fewer fact and preference memories than onboarded_at describe the student.
fn is_new_student(sections: &Sections<'_>) -> bool {
    let known = sections
        .memory
        .iter()
        .filter(|memory| matches!(memory.kind, MemoryKind::Fact | MemoryKind::Preference))
        .count();
    known < sections.templates.onboarded_at
}

/// The capabilities block, when there is one.
pub(super) fn capabilities_block(sections: &Sections<'_>) -> Option<String> {
    let capabilities = sections.capabilities.trim();
    if capabilities.is_empty() {
        return None;
    }
    let header = sections.templates.capabilities_header.trim();
    Some(format!("{header}\n{capabilities}"))
}

/// The header and every memory that fits budget. None when there is no memory.
pub(super) fn memory_block(
    sections: &Sections<'_>,
    budget: usize,
    chars_per_token: usize,
) -> Option<MemoryBlock> {
    if sections.memory.is_empty() {
        return None;
    }
    let mut text = format!("{}\n", sections.templates.memory_header.trim());
    let mut tokens = estimate(&text, chars_per_token);
    let mut count = 0;
    for memory in sections.memory {
        let line = memory_line(memory);
        let cost = estimate(&line, chars_per_token);
        if tokens + cost > budget {
            break;
        }
        text.push_str(&line);
        tokens += cost;
        count += 1;
    }
    Some(MemoryBlock {
        text,
        tokens,
        count,
    })
}

// the [id] in front is there so the model can say "forget a1b2" and we know which memory it means.
/// One memory as a prompt line: its short id, kind, content and date.
fn memory_line(memory: &Memory) -> String {
    let when = match (memory.kind, memory.expires_at) {
        (MemoryKind::Task, Some(due)) => format!("due {}", due.format("%Y-%m-%d")),
        _ => memory.created_at.format("%Y-%m-%d").to_string(),
    };
    format!(
        "- [{}] {}: {} ({when})\n",
        memory.short_id(),
        memory.kind.as_str(),
        memory.content.trim()
    )
}

// on discord you can reply to an old message with just "what about friday?". that means nothing
// without the message it points to, so we bring that one along.
/// The message of ours the caller replied to, quoted under its header and cut to budget.
pub(super) fn reply_block(
    ctx: &RequestContext,
    sections: &Sections<'_>,
    budget: usize,
    chars_per_token: usize,
) -> Option<String> {
    let quoted = ctx.reply_to.as_deref()?.trim();
    if quoted.is_empty() {
        return None;
    }
    let header = sections.templates.reply_header.trim();
    let room = budget.saturating_sub(estimate(header, chars_per_token));
    if room == 0 {
        return None;
    }
    let mut kept = String::new();
    for line in quoted.lines() {
        let longer = if kept.is_empty() {
            line.to_owned()
        } else {
            format!("{kept}\n{line}")
        };
        if estimate(&longer, chars_per_token) > room {
            break;
        }
        kept = longer;
    }
    // not even the first line fits, so take what we can of it.
    if kept.is_empty() {
        let limit = room.saturating_mul(chars_per_token);
        kept = quoted.chars().take(limit).collect();
    }
    Some(format!("{header}\n{kept}"))
}

/// One block naming every file the user attached, when there is one.
pub(super) fn uploads_block(sections: &Sections<'_>) -> Option<String> {
    if sections.uploads.is_empty() {
        return None;
    }
    Some(sections.uploads.join("\n\n"))
}
