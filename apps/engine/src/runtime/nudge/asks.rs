//! The nudges the background agent writes: which are due now, and running one.

use std::time::Instant;

use chrono::Datelike;

use super::nudger::{Nudger, failed};
use super::rules::{
    DAY_ENDS, EVENING_ENDS, Facts, SourcedItem, day_key, is_exam_week, is_work, week_key, when,
};
use crate::core::types::agent::context::RequestContext;
use crate::core::types::nudge::{Nudge, NudgeKind, Person};

/// How far ahead the late study check looks: the rest of today and all of tomorrow's classes.
const STUDY_HOURS: i64 = 30;
/// Earlier nudges of a kind the agent is told about, so it does not repeat itself.
const RECENT_TOLD: usize = 4;
/// A longer answer that starts with the nothing word still says something.
const LONGEST_NOTHING: usize = 80;

/// A nudge the background agent writes, before it runs.
pub(super) struct Ask {
    pub(super) kind: NudgeKind,
    pub(super) key: String,
    instruction: String,
}

impl Nudger {
    /// The nudges the background agent writes that are due now, most useful first.
    pub(super) fn due_asks(&self, facts: &Facts<'_>) -> Vec<Ask> {
        if self.background.is_none() {
            return Vec::new();
        }
        let settings = &self.settings;
        let mut asks = Vec::new();
        asks.extend(self.study_ask(facts));
        // these two are about fun things, so only for someone we know and not in an exam week.
        if facts.knows_them() && !is_exam_week(facts, &settings.rules) {
            let openings_day = is_weekday(facts, settings.opportunity_weekday);
            if openings_day && facts.hour_in(settings.opportunity_hour..DAY_ENDS) {
                asks.push(self.ask(
                    NudgeKind::Opportunity,
                    week_key("opportunity", facts.today()),
                    &settings.opportunity_prompt,
                ));
            }
            if facts.hour_in(settings.event_hour..DAY_ENDS) {
                asks.push(self.ask(
                    NudgeKind::Event,
                    day_key("event", facts.today()),
                    &settings.event_prompt,
                ));
            }
        }
        let calendar_day = is_weekday(facts, settings.calendar_weekday);
        if calendar_day && facts.hour_in(settings.calendar_hour..DAY_ENDS) {
            asks.push(self.ask(
                NudgeKind::Calendar,
                week_key("calendar", facts.today()),
                &settings.calendar_prompt,
            ));
        }
        asks
    }

    /// The late study check, when it is late enough and something is due by tomorrow.
    fn study_ask(&self, facts: &Facts<'_>) -> Option<Ask> {
        let settings = &self.settings;
        if !facts.hour_in(settings.study_hour..EVENING_ENDS) {
            return None;
        }
        let is_own_work = |(tool, _): &&SourcedItem| is_work(tool);
        let (_, item) = facts.within(STUDY_HOURS).find(is_own_work)?;
        let prompt = settings
            .study_prompt
            .replace("{item}", &item.title)
            .replace("{due}", &when(item, facts.now, facts.offset));
        Some(self.ask(NudgeKind::Study, day_key("study", facts.today()), &prompt))
    }

    /// One ask, told what to answer when nothing is worth sending.
    fn ask(&self, kind: NudgeKind, key: String, prompt: &str) -> Ask {
        Ask {
            kind,
            key,
            instruction: prompt.replace("{nothing}", &self.settings.nothing),
        }
    }

    // we let the agent write the nudge, but it is allowed to say "nothing", and then nobody gets
    // a message. without that way out a model always finds something to say.
    /// Runs one background ask and sends what it wrote. The key is marked either way.
    pub(super) async fn run_ask(
        &self,
        who: &Person,
        ctx: &RequestContext,
        ask: Ask,
    ) -> Result<bool, String> {
        let Some(background) = &self.background else {
            return Ok(false);
        };
        let instruction = self.with_already_told(who, &ask).await?;
        let mut ctx = ctx.clone();
        ctx.deadline = Instant::now() + self.settings.ask_timeout;
        let text = match background.ask(&ctx, &instruction).await {
            Ok(text) => text,
            // failed asks get marked as done too. sounds wrong, but otherwise a broken tool would
            // be retried on every tick, all day, one model call each.
            Err(reason) => {
                tracing::warn!(kind = ask.kind.as_str(), %reason, "a background nudge failed");
                self.mark_sent(who, ask.kind, &[ask.key]).await?;
                return Ok(false);
            }
        };
        if self.is_nothing(&text) {
            self.mark_sent(who, ask.kind, &[ask.key]).await?;
            return Ok(false);
        }
        let nudge = Nudge {
            kind: ask.kind,
            keys: vec![ask.key],
            text: text.trim().to_owned(),
        };
        self.send(who, &nudge).await?;
        Ok(true)
    }

    /// The instruction of an ask, with what the student was told lately where it asks for that.
    async fn with_already_told(&self, who: &Person, ask: &Ask) -> Result<String, String> {
        if !ask.instruction.contains("{already}") {
            return Ok(ask.instruction.clone());
        }
        let told = self
            .store
            .recent(who, ask.kind, RECENT_TOLD)
            .await
            .map_err(failed("reading recent nudges"))?;
        let already = if told.is_empty() {
            "nothing yet".to_owned()
        } else {
            told.join(" | ")
        };
        Ok(ask.instruction.replace("{already}", &already))
    }

    /// Whether the agent said there is nothing worth sending.
    fn is_nothing(&self, text: &str) -> bool {
        let bare = text
            .trim()
            .trim_matches(|character: char| !character.is_alphanumeric())
            .to_ascii_uppercase();
        let nothing = self.settings.nothing.to_ascii_uppercase();
        bare.is_empty()
            || bare == nothing
            || (bare.starts_with(&format!("{nothing} ")) && bare.len() < LONGEST_NOTHING)
    }
}

/// Whether today is this local weekday, 1 for Monday.
fn is_weekday(facts: &Facts<'_>, weekday: u32) -> bool {
    facts.local().weekday().number_from_monday() == weekday
}
