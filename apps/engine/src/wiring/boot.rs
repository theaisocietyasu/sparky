//! Boot checks that fail fast when the prompt cannot fit the model or the tools crowd it.

// checks before we open the door. all of them are about one sum: does the prompt + the answer fit
// in what the model can hold? if not, the server would cut the prompt or fail in the middle of a
// long chat, which is really hard to notice. so do the math once at boot and refuse to start,
// with a message that says which number to change.

use crate::core::config::Config;
use crate::core::types::model::tokens::estimate;
use crate::runtime::harness::tools::ToolSet;
use crate::runtime::model::props;

// example: 32k context with 2 slots = 16k per slot. the prompt can be 10.5k, plus 30% because our
// token count is only a guess = 13.6k, so about 2.7k are left for the answer.
/// Fails boot if the biggest prompt plus reply cannot fit one slot; skipped if context unreported.
pub(super) async fn fits_the_slot(config: &Config) -> anyhow::Result<()> {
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

/// Fails boot if tools crowd the prompt: capabilities must fit its budget, schemas leave half free.
pub(super) fn fits_the_prompt(
    config: &Config,
    tools: &ToolSet,
    capabilities: &str,
) -> anyhow::Result<()> {
    let cpt = config.agent.chars_per_token;
    let listed = estimate(capabilities, cpt);
    if listed > config.agent.capabilities_budget_tokens {
        anyhow::bail!(
            "the capabilities section needs about {listed} tokens but \
             agent.capabilities_budget_tokens is {}; raise it or disable tools",
            config.agent.capabilities_budget_tokens
        );
    }
    let schemas = tools.estimated_tokens(cpt);
    if schemas > config.agent.prompt_budget_tokens / 2 {
        anyhow::bail!(
            "the tool schemas need about {schemas} tokens, over half of \
             agent.prompt_budget_tokens ({}); raise it or disable tools",
            config.agent.prompt_budget_tokens
        );
    }
    Ok(())
}

/// Fails boot if the sections every private prompt carries leave no room for history and a tool
/// result. Measured with every rule section and tool, which is the largest a prompt gets.
pub(super) fn fits_the_sections(
    config: &Config,
    system_prompt: &str,
    capabilities: &str,
    tools: &ToolSet,
) -> anyhow::Result<()> {
    let cpt = config.agent.chars_per_token;
    let prompt = &config.prompt;
    let system = [
        system_prompt,
        &prompt.role_line,
        &prompt.memory_rules,
        &prompt.discovery_rules,
        &prompt.proactive_rules,
        &prompt.onboarding_rules,
        &prompt.widget_rules,
        &prompt.date_line,
    ]
    .join("\n\n");
    let capabilities = format!("{}\n{capabilities}", prompt.capabilities_header);
    let measured = [
        ("system prompt and rules", estimate(&system, cpt)),
        ("capabilities", estimate(&capabilities, cpt)),
        ("tool schemas", tools.estimated_tokens(cpt)),
    ];
    let room = config
        .agent
        .turn_room(&measured)
        .map_err(anyhow::Error::msg)?;
    tracing::info!(
        system = measured[0].1,
        capabilities = measured[1].1,
        schemas = measured[2].1,
        turn_room = room,
        "prompt budget checked"
    );
    Ok(())
}
