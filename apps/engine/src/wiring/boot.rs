//! Boot checks that fail fast when the prompt cannot fit the model or the tools crowd it.

// checks before we open the door. all of them are about one sum: does the prompt + the answer fit
// in what the model can hold? if not, the server would cut the prompt or fail in the middle of a
// long chat, which is really hard to notice. so do the math once at boot and refuse to start,
// with a message that says which number to change.

use super::tools::Registry;
use crate::core::config::Config;
use crate::core::types::model::tokens::estimate;
use crate::runtime::harness::agent::prompt::capability;
use crate::runtime::model::props;

// example: 32k context with 2 slots = 16k per slot. the prompt can be 10.5k, plus 30% because our
// token count is only a guess = 13.6k, so about 2.7k are left for the answer.
/// Fails boot if the biggest prompt plus reply cannot fit one slot; skipped if context unreported.
pub(super) async fn ensure_slot_fits(config: &Config) -> anyhow::Result<()> {
    let slot = match props::slot_context(&config.model.base_url, &config.model.api_key).await {
        Ok(slot) => u64::from(slot),
        Err(error) => {
            tracing::warn!(%error, "could not read the chat server context; the prompt budget is not checked against it");
            return Ok(());
        }
    };
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        clippy::cast_precision_loss
    )]
    let prompt = (config.agent.prompt_budget_tokens as f64
        * (1.0 + config.agent.prompt_estimate_headroom))
        .ceil() as u64;
    let plain = prompt + u64::from(config.model.max_tokens_without_thinking);
    if plain > slot {
        anyhow::bail!(
            "one chat server slot holds {slot} tokens, but a prompt of up to {prompt} tokens \
             (agent.prompt_budget_tokens with agent.prompt_estimate_headroom) and \
             model.max_tokens_without_thinking need {plain}; raise SPARKY_CHAT_CTX or lower \
             SPARKY_CHAT_PARALLEL, or lower those settings"
        );
    }
    let thinking = prompt + u64::from(config.model.max_tokens);
    if thinking > slot {
        tracing::warn!(
            slot,
            needed = thinking,
            "a call that thinks can run out of room before it answers"
        );
    }
    Ok(())
}

/// Fails boot if the instructions, the capabilities and the tool schemas leave too little room.
/// Measured with every tool offered, which is the largest a prompt gets.
pub(super) fn ensure_prompt_fits(
    config: &Config,
    system_prompt: &str,
    registry: &Registry,
) -> anyhow::Result<()> {
    let chars_per_token = config.agent.chars_per_token;
    let definitions = registry.tools.definitions();
    let offered = capability::from_definitions(&definitions, &registry.remote_names);
    let capabilities = capability::render(&offered);
    let schema_tokens = registry.tools.estimated_tokens(chars_per_token);
    ensure_capabilities_fit(config, estimate(&capabilities, chars_per_token))?;
    ensure_schemas_fit(config, schema_tokens)?;

    let rules = fixed_rules(config, system_prompt);
    let section = format!("{}\n{capabilities}", config.prompt.capabilities_header);
    let rule_tokens = estimate(&rules, chars_per_token);
    let capability_tokens = estimate(&section, chars_per_token);
    let turn_room = config
        .agent
        .turn_room(&[
            ("system prompt and rules", rule_tokens),
            ("capabilities", capability_tokens),
            ("tool schemas", schema_tokens),
        ])
        .map_err(anyhow::Error::msg)?;
    tracing::info!(
        system = rule_tokens,
        capabilities = capability_tokens,
        schemas = schema_tokens,
        turn_room,
        "prompt budget checked"
    );
    Ok(())
}

/// The capabilities section must fit the budget it has.
fn ensure_capabilities_fit(config: &Config, tokens: usize) -> anyhow::Result<()> {
    let budget = config.agent.capabilities_budget_tokens;
    if tokens > budget {
        anyhow::bail!(
            "the capabilities section needs about {tokens} tokens but \
             agent.capabilities_budget_tokens is {budget}; raise it or disable tools"
        );
    }
    Ok(())
}

/// The tool schemas must leave half of the prompt free.
fn ensure_schemas_fit(config: &Config, tokens: usize) -> anyhow::Result<()> {
    let budget = config.agent.prompt_budget_tokens;
    if tokens > budget / 2 {
        anyhow::bail!(
            "the tool schemas need about {tokens} tokens, over half of \
             agent.prompt_budget_tokens ({budget}); raise it or disable tools"
        );
    }
    Ok(())
}

/// The instructions with every rule section a private prompt can carry.
fn fixed_rules(config: &Config, system_prompt: &str) -> String {
    let prompt = &config.prompt;
    let sections = [
        system_prompt,
        &prompt.role_line,
        &prompt.memory_rules,
        &prompt.discovery_rules,
        &prompt.proactive_rules,
        &prompt.onboarding_rules,
        &prompt.widget_rules,
        &prompt.date_line,
    ];
    sections.join("\n\n")
}
