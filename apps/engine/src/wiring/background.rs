//! The nudge loop: the background agent over the read-only tools, and the loop that drives it.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use chrono::FixedOffset;

use super::Stores;
use crate::core::config::{Config, Nudges};
use crate::core::traits::nudge::Background;
use crate::core::traits::tools::upcoming::UpcomingSource;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::nudge::NudgePrefs;
use crate::core::types::trace::RunStatus;
use crate::runtime::harness::agent::Agent;
use crate::runtime::nudge::rules::Rules;
use crate::runtime::nudge::{Nudger, Settings, run_nudges};

/// The agent run for one student with no conversation kept.
struct AgentBackground {
    agent: Agent,
}

#[async_trait]
impl Background for AgentBackground {
    async fn ask(&self, ctx: &RequestContext, instruction: &str) -> Result<String, String> {
        let answer = self
            .agent
            .run(ctx, instruction)
            .await
            .map_err(|error| error.to_string())?;
        match answer.status {
            RunStatus::Answered => Ok(answer.text),
            other => Err(format!("the run ended {other:?}")),
        }
    }
}

/// Quiet time and kinds for a student who set nothing.
pub(super) fn defaults(config: &Config) -> NudgePrefs {
    NudgePrefs {
        quiet_start: config.nudges.quiet_start,
        quiet_end: config.nudges.quiet_end,
        off: Vec::new(),
    }
}

/// Starts the nudge loop when nudges are on and the local store holds them.
pub(super) fn start(
    config: &Config,
    agent: &Agent,
    stores: &Stores,
    sources: Vec<Arc<dyn UpcomingSource>>,
) -> anyhow::Result<()> {
    let Some(store) = stores.nudges.clone() else {
        return Ok(());
    };
    let settings = settings(config)?;
    let background: Arc<dyn Background> = Arc::new(AgentBackground {
        // the background agent only gets tools that read. nobody is watching when it runs, so it
        // shouldnt be able to change anything.
        agent: agent.background(),
    });
    let labels: Vec<&str> = sources.iter().map(|source| source.label()).collect();
    tracing::info!(sources = %labels.join(", "), "nudges on");
    let nudger = Nudger::new(
        store,
        sources,
        Some(Arc::clone(&stores.memory)),
        Some(background),
        settings,
    );
    tokio::spawn(run_nudges(
        Arc::new(nudger),
        Duration::from_secs(config.nudges.tick_secs),
    ));
    Ok(())
}

/// The settings of the loop, from the configuration.
fn settings(config: &Config) -> anyhow::Result<Settings> {
    let nudges = &config.nudges;
    let offset = FixedOffset::east_opt(config.prompt.utc_offset_hours * 3600)
        .ok_or_else(|| anyhow::anyhow!("prompt.utc_offset_hours is out of range"))?;
    Ok(Settings {
        rules: rules(nudges),
        active_days: i64::from(nudges.active_days),
        daily_cap: nudges.daily_cap,
        defaults: defaults(config),
        offset,
        event_hour: nudges.event_hour,
        study_hour: nudges.study_hour,
        calendar_weekday: nudges.calendar_weekday,
        calendar_hour: nudges.calendar_hour,
        ask_timeout: Duration::from_secs(nudges.ask_timeout_secs),
        keep_days: i64::from(nudges.keep_days),
        nothing: nudges.nothing.clone(),
        event_prompt: nudges.event_prompt.clone(),
        calendar_prompt: nudges.calendar_prompt.clone(),
        study_prompt: nudges.study_prompt.clone(),
        opportunity_weekday: nudges.opportunity_weekday,
        opportunity_hour: nudges.opportunity_hour,
        opportunity_prompt: nudges.opportunity_prompt.clone(),
    })
}

/// The settings of the rules, from the configuration.
fn rules(nudges: &Nudges) -> Rules {
    Rules {
        brief_hour: nudges.brief_hour,
        brief_days: nudges.brief_days,
        week_plan_hour: nudges.week_plan_hour,
        due_soon_hours: nudges.due_soon_hours,
        start_early_days: nudges.start_early_days,
        big_work: lowercase(&nudges.big_work),
        new_item_days: nudges.new_item_days,
        follow_up_days: nudges.follow_up_days,
        follow_up_max_days: nudges.follow_up_max_days,
        after_due_hours: nudges.after_due_hours,
        after_due_lines: nudges.after_due_lines.clone(),
        exam_words: lowercase(&nudges.exam_words),
        exam_week_min: nudges.exam_week_min,
        exam_week_lines: nudges.exam_week_lines.clone(),
        wins_hour: nudges.wins_hour,
        wins_min: nudges.wins_min,
        wins_lines: nudges.wins_lines.clone(),
        tips_days: nudges.tips_days,
        tip_hour: nudges.tip_hour,
        tips: nudges.tips.clone(),
    }
}

/// Words in lower case, the way titles are compared with them.
fn lowercase(words: &[String]) -> Vec<String> {
    words.iter().map(|word| word.to_lowercase()).collect()
}
