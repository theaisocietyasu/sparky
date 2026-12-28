//! The agent and its helpers: loop limits, task models, compaction, guardrail, traces.

// one model, many small jobs. the agent, the summarizer, the fact check and the home router are
// all the same model with a different instruction and a different token limit.

use std::sync::Arc;
use std::time::Duration;

use crate::core::config::Config;
use crate::core::traits::conversation::compaction::Compactor;
use crate::core::traits::model::ModelProvider;
use crate::core::traits::safety::guardrail::Guardrail;
use crate::core::traits::trace::TraceSink;
use crate::core::types::agent::AgentConfig;
use crate::routes::home::HomeRules;
use crate::runtime::harness::agent::ground::Grounding;
use crate::runtime::harness::agent::task::{Task, TaskConfig};
use crate::runtime::harness::compact::{self, ChatCompactor};
use crate::runtime::harness::safety::guardrail::{RuleGuardrail, Rules};
use crate::runtime::harness::trace::{JsonlSink, NullSink};

/// The loop limits and budgets, gathered from the sections that own them.
pub(super) fn agent_config(config: &Config) -> AgentConfig {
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
pub(super) fn task_config(config: &Config) -> TaskConfig {
    TaskConfig {
        provider_name: config.telemetry.provider_name.as_str().into(),
        model_name: config.model.name.as_str().into(),
        max_span_value_chars: config.agent.max_span_value_chars,
        ..TaskConfig::default()
    }
}

/// The chat agent, when compaction is on. Shares the model the loop calls.
pub(super) fn compactor(
    config: &Config,
    model: &Arc<dyn ModelProvider>,
) -> Option<Arc<dyn Compactor>> {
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
pub(super) fn grounding(config: &Config, model: &Arc<dyn ModelProvider>) -> Option<Grounding> {
    let set = &config.grounding;
    set.enabled.then(|| {
        let task = Task::new(
            Arc::clone(model),
            "grounding",
            set.prompt.trim(),
            TaskConfig {
                max_tokens: set.max_tokens,
                temperature: 0.0,
                timeout: Duration::from_secs(set.timeout_secs),
                ..task_config(config)
            },
        );
        Grounding::new(task, set.retry_line.trim())
    })
}

/// The response gate, when it is enabled. The registered tool names are protected from answers.
pub(super) fn guardrail(config: &Config, tool_names: &[String]) -> Option<Arc<dyn Guardrail>> {
    config.guardrail.enabled.then(|| {
        let mut rules = Rules::from(&config.guardrail);
        rules.protect_tools(tool_names);
        Arc::new(RuleGuardrail::new(rules)) as Arc<dyn Guardrail>
    })
}

/// Where traces are recorded, or a sink dropping them if off; old traces are pruned here once.
pub(super) fn trace_sink(config: &Config) -> anyhow::Result<Arc<dyn TraceSink>> {
    if !config.trace.enabled {
        tracing::info!("jsonl traces are off");
        return Ok(Arc::new(NullSink));
    }
    let sink = JsonlSink::new(&config.trace.dir, config.trace.max_file_bytes)?;
    if config.trace.retention_hours > 0 {
        let older_than = Duration::from_secs(config.trace.retention_hours * 3_600);
        let pruner = JsonlSink::new(&config.trace.dir, config.trace.max_file_bytes)?;
        let dir = config.trace.dir.clone();
        tokio::spawn(async move {
            loop {
                match pruner.prune(older_than) {
                    Ok(removed) if removed > 0 => {
                        tracing::info!(removed, dir = %dir, "pruned old traces");
                    }
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, dir = %dir, "trace prune failed"),
                }
                tokio::time::sleep(Duration::from_hours(1)).await;
            }
        });
    }
    Ok(Arc::new(sink))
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
