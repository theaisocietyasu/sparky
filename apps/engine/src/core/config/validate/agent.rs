//! The agent loop: its limits and budgets, the model, compaction and the grounding check.

use super::{ensure, is_blank};
use crate::core::config::{Agent, Compaction, Config, ConfigError, Grounding, Model, Prompt};
use crate::core::types::agent::thinking::{ThinkingRules, words};

/// Rejects a loop that could not run or answer.
pub(super) fn validate(config: &Config) -> Result<(), ConfigError> {
    validate_prompt(&config.prompt)?;
    validate_limits(&config.agent)?;
    validate_thinking(&config.agent.thinking)?;
    validate_model(&config.model)?;
    validate_compaction(&config.compaction, config.agent.history_budget_tokens)?;
    validate_grounding(&config.grounding)?;
    validate_budgets(&config.agent)
}

/// Rejects a clock that does not exist.
fn validate_prompt(prompt: &Prompt) -> Result<(), ConfigError> {
    ensure(
        (-14..=14).contains(&prompt.utc_offset_hours),
        format!(
            "prompt.utc_offset_hours must be between -14 and 14, got {}",
            prompt.utc_offset_hours
        ),
    )
}

/// Rejects loop limits that leave the loop unable to run.
fn validate_limits(agent: &Agent) -> Result<(), ConfigError> {
    ensure(
        agent.chars_per_token > 0,
        "agent.chars_per_token must be at least 1",
    )?;
    ensure(
        agent.prompt_budget_tokens > 0,
        "agent.prompt_budget_tokens must be at least 1",
    )?;
    ensure(agent.max_steps > 0, "agent.max_steps must be at least 1")?;
    ensure(
        agent.answer_reserve_secs < agent.request_timeout_secs,
        "agent.answer_reserve_secs must be below agent.request_timeout_secs",
    )?;
    ensure(
        (0.0..=2.0).contains(&agent.prompt_estimate_headroom),
        "agent.prompt_estimate_headroom must be between 0 and 2",
    )?;
    ensure(
        agent.retry_cap_ms >= agent.retry_base_ms,
        "agent.retry_cap_ms is below agent.retry_base_ms",
    )
}

/// Rejects a section budget over the budget of the whole prompt.
fn validate_budgets(agent: &Agent) -> Result<(), ConfigError> {
    let total = agent.prompt_budget_tokens;
    for (section, budget) in [
        ("history", agent.history_budget_tokens),
        ("memory", agent.memory_budget_tokens),
        ("capabilities", agent.capabilities_budget_tokens),
    ] {
        ensure(
            budget <= total,
            format!(
                "agent.{section}_budget_tokens ({budget}) exceeds agent.prompt_budget_tokens ({total})"
            ),
        )?;
    }
    Ok(())
}

/// Rejects a thinking cue that holds no word to match.
fn validate_thinking(rules: &ThinkingRules) -> Result<(), ConfigError> {
    for cue in &rules.cues {
        ensure(
            !words(cue).is_empty(),
            format!("agent.thinking.cues holds {cue:?}, which has no word to match"),
        )?;
    }
    Ok(())
}

/// Rejects a model section leaving no room to answer, or with a non-finite sampling value.
fn validate_model(model: &Model) -> Result<(), ConfigError> {
    ensure(
        model.max_tokens > 0 && model.max_tokens_without_thinking > 0,
        "model.max_tokens and model.max_tokens_without_thinking must be at least 1",
    )?;
    for (key, value) in model.sampling.floats() {
        ensure(
            value.is_none_or(f64::is_finite),
            format!("model.sampling.{key} must be a finite number"),
        )?;
    }
    Ok(())
}

/// Rejects a compaction whose result would not fit into the history it is for.
fn validate_compaction(compaction: &Compaction, history: usize) -> Result<(), ConfigError> {
    if !compaction.enabled {
        return Ok(());
    }
    ensure(
        compaction.max_tokens > 0,
        "compaction.max_tokens must be at least 1",
    )?;
    ensure(
        compaction.keep_share > 0.0 && compaction.keep_share < 1.0,
        "compaction.keep_share must be above 0 and below 1",
    )?;
    let kept = compaction.keep_tokens(history);
    let needed = kept + compaction.max_tokens as usize;
    ensure(
        needed <= history,
        format!(
            "a compaction keeps {kept} tokens of turns and writes a summary of up to {} \
             (compaction.keep_share and compaction.max_tokens), {needed} in all, over \
             agent.history_budget_tokens = {history}; the summary would be trimmed from the prompt",
            compaction.max_tokens
        ),
    )
}

/// Rejects a grounding check that would ask or answer with nothing.
fn validate_grounding(grounding: &Grounding) -> Result<(), ConfigError> {
    if !grounding.enabled {
        return Ok(());
    }
    ensure(
        !is_blank(&grounding.prompt) && !is_blank(&grounding.retry_line),
        "grounding.prompt and grounding.retry_line must be set, or set grounding.enabled = false",
    )?;
    ensure(
        grounding.max_tokens > 0 && grounding.timeout_secs > 0,
        "grounding.max_tokens and grounding.timeout_secs must be at least 1",
    )
}
