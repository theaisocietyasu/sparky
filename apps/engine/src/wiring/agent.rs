//! The agent and its helpers: the model, loop limits, compaction, guardrail, the small tasks.

// one model, many small jobs. the agent, the summarizer, the fact check and the home router are
// all the same model with a different instruction and a different token limit.

use std::sync::Arc;
use std::time::Duration;

use super::store::Stores;
use super::tools::Registry;
use crate::core::config::Config;
use crate::core::traits::conversation::compaction::Compactor;
use crate::core::traits::model::ModelProvider;
use crate::core::traits::safety::guardrail::Guardrail;
use crate::core::traits::tools::sandbox::Sandbox;
use crate::core::traits::trace::TraceSink;
use crate::core::types::agent::AgentConfig;
use crate::routes::home::HomeRules;
use crate::runtime::harness::agent::ground::Grounding;
use crate::runtime::harness::agent::task::{Task, TaskConfig};
use crate::runtime::harness::agent::{Agent, AgentDeps, PromptText};
use crate::runtime::harness::compact::{self, ChatCompactor};
use crate::runtime::harness::safety::guardrail::{RuleGuardrail, Rules};
use crate::runtime::harness::safety::policy::RiskPolicy;
use crate::runtime::model::limit::Limited;
use crate::runtime::model::rig_openai::{self, RigChat};
use crate::runtime::tools::files::HttpFiles;

/// The chat model, behind the queue that matches the slots its server has.
pub(super) fn chat_model(config: &Config) -> anyhow::Result<Arc<dyn ModelProvider>> {
    let client = rig_openai::client(&config.model.base_url, &config.model.api_key)
        .map_err(|error| anyhow::anyhow!("model client: {error}"))?;
    let params = config.model.additional_params()?;
    let chat = Arc::new(RigChat::new(client, &config.model.name, params));
    if config.agent.model_slots == 0 {
        return Ok(chat);
    }
    let max_wait = Duration::from_secs(config.agent.model_queue_wait_secs);
    Ok(Arc::new(Limited::new(
        chat,
        config.agent.model_slots,
        max_wait,
    )))
}

/// The agent over everything built before it.
pub(super) fn build_agent(
    config: &Config,
    system_prompt: String,
    model: Arc<dyn ModelProvider>,
    trace: Arc<dyn TraceSink>,
    stores: &Stores,
    sandbox: Option<Arc<dyn Sandbox>>,
    registry: Registry,
) -> anyhow::Result<Agent> {
    let files = HttpFiles::new(config.agent.file_hosts.clone(), config.agent.max_file_bytes)
        .map_err(|error| anyhow::anyhow!("attachments: {error}"))?;
    let grounding = grounding(config, &model);
    let deps = AgentDeps {
        compactor: compactor(config, &model),
        guardrail: guardrail(config, &registry),
        model,
        tools: registry.tools,
        policy: Arc::new(RiskPolicy::from(&config.policy)),
        trace,
        conversations: Some(Arc::clone(&stores.conversations)),
        memory: Some(Arc::clone(&stores.memory)),
        confirmations: Some(Arc::clone(&stores.confirmations)),
        sandbox,
        files: Some(Arc::new(files)),
    };
    let mut agent = Agent::new(deps, agent_config(config), system_prompt)
        .with_prompt_text(PromptText::from(&config.prompt))
        .with_mcp_names(registry.remote_names);
    if let Some(grounding) = grounding {
        agent = agent.with_grounding(grounding);
    }
    Ok(agent)
}

/// The loop limits and budgets, gathered from the sections that own them.
fn agent_config(config: &Config) -> AgentConfig {
    AgentConfig {
        provider_name: config.telemetry.provider_name.as_str().into(),
        model_name: config.model.name.as_str().into(),
        max_steps: config.agent.max_steps,
        max_model_retries: config.agent.max_model_retries,
        tool_timeout: Duration::from_secs(config.agent.tool_timeout_secs),
        answer_reserve: Duration::from_secs(config.agent.answer_reserve_secs),
        max_tool_calls: config.agent.max_tool_calls,
        confirmation_ttl: Duration::from_secs(config.agent.confirmation_ttl_secs),
        max_tokens: config.model.max_tokens,
        max_tokens_without_thinking: config.model.max_tokens_without_thinking,
        temperature: config.agent.temperature,
        upload_preview_chars: config.agent.upload_preview_chars,
        upload_match_chars: config.agent.upload_match_chars,
        upload_ocr_pages: config.agent.upload_ocr_pages,
        history_turns: config.agent.history_turns,
        history_keep: config
            .compaction
            .keep_tokens(config.agent.history_budget_tokens),
        retry_base_ms: config.agent.retry_base_ms,
        retry_cap_ms: config.agent.retry_cap_ms,
        max_span_value_chars: config.agent.max_span_value_chars,
        tool_result_to_file_chars: config.agent.tool_result_to_file_chars,
        usd_per_m_prompt: config.model.usd_per_m_prompt,
        usd_per_m_completion: config.model.usd_per_m_completion,
        budget: config.agent.budget(),
        thinking: config.agent.thinking.clone(),
        stream: config.agent.stream,
        stream_block_chars: config.agent.stream_block_chars,
    }
}

/// A task config carrying the span settings, with the call settings at their defaults.
fn task_config(config: &Config) -> TaskConfig {
    TaskConfig {
        provider_name: config.telemetry.provider_name.as_str().into(),
        model_name: config.model.name.as_str().into(),
        max_span_value_chars: config.agent.max_span_value_chars,
        ..TaskConfig::default()
    }
}

/// The chat agent, when compaction is on. Shares the model the loop calls.
fn compactor(config: &Config, model: &Arc<dyn ModelProvider>) -> Option<Arc<dyn Compactor>> {
    if !config.compaction.enabled {
        return None;
    }
    let instructions = config
        .compaction
        .instructions
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .unwrap_or(compact::INSTRUCTIONS);
    let task = Task::new(
        Arc::clone(model),
        "compaction",
        instructions,
        TaskConfig {
            max_tokens: config.compaction.max_tokens,
            temperature: config.compaction.temperature,
            timeout: Duration::from_secs(config.compaction.timeout_secs),
            ..task_config(config)
        },
    );
    Some(Arc::new(ChatCompactor::new(task)))
}

/// The check on answers written without tools, when it is enabled. Shares the model the loop calls.
fn grounding(config: &Config, model: &Arc<dyn ModelProvider>) -> Option<Grounding> {
    let settings = &config.grounding;
    if !settings.enabled {
        return None;
    }
    let task = Task::new(
        Arc::clone(model),
        "grounding",
        settings.prompt.trim(),
        TaskConfig {
            max_tokens: settings.max_tokens,
            temperature: 0.0,
            timeout: Duration::from_secs(settings.timeout_secs),
            ..task_config(config)
        },
    );
    Some(Grounding::new(task, settings.retry_line.trim()))
}

/// The response gate, when it is enabled. The registered tool names are protected from answers.
fn guardrail(config: &Config, registry: &Registry) -> Option<Arc<dyn Guardrail>> {
    if !config.guardrail.enabled {
        return None;
    }
    let mut tool_names = Vec::new();
    for definition in registry.tools.definitions() {
        tool_names.push(definition.name);
    }
    let mut rules = Rules::from(&config.guardrail);
    rules.protect_tools(&tool_names);
    Some(Arc::new(RuleGuardrail::new(rules)))
}

/// The home chat rules: the welcome, and the choice that moves a new topic into a thread.
pub(super) fn home_rules(config: &Config, model: &Arc<dyn ModelProvider>) -> HomeRules {
    let router = config.home.threads.then(|| {
        Arc::new(Task::new(
            Arc::clone(model),
            "home_route",
            config.home.route_prompt.trim(),
            TaskConfig {
                max_tokens: config.home.route_max_tokens,
                temperature: 0.0,
                timeout: Duration::from_secs(config.home.route_timeout_secs),
                ..task_config(config)
            },
        ))
    });
    HomeRules {
        welcome: config.home.welcome.clone(),
        router,
    }
}
