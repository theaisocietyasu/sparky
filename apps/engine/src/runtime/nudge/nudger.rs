//! The nudge loop: on each pass, looks at every active student and sends what is worth saying.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration as StdDuration;

use chrono::{DateTime, Duration, NaiveTime, Timelike, Utc};

use super::rules::{self, Action, Facts, SourcedItem};
use super::settings::Settings;
use crate::core::traits::memory::MemoryStore;
use crate::core::traits::nudge::{Background, NudgeStore};
use crate::core::traits::tools::upcoming::UpcomingSource;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::Visibility;
use crate::core::types::memory::Memory;
use crate::core::types::nudge::{Nudge, NudgeKind, NudgePrefs, Person};
use crate::core::types::store::StoreError;

/// Days back that items are read, so a finished week can still be looked at.
const DAYS_BACK: i64 = 7;

/// The loop over every active student.
pub struct Nudger {
    pub(super) store: Arc<dyn NudgeStore>,
    sources: Vec<Arc<dyn UpcomingSource>>,
    memory: Option<Arc<dyn MemoryStore>>,
    pub(super) background: Option<Arc<dyn Background>>,
    pub(super) settings: Settings,
}

impl Nudger {
    /// A loop over the store, the upcoming sources, the memories, and the background agent.
    pub fn new(
        store: Arc<dyn NudgeStore>,
        sources: Vec<Arc<dyn UpcomingSource>>,
        memory: Option<Arc<dyn MemoryStore>>,
        background: Option<Arc<dyn Background>>,
        settings: Settings,
    ) -> Self {
        Self {
            store,
            sources,
            memory,
            background,
            settings,
        }
    }

    /// One pass over every active student. Returns how many nudges went out.
    pub async fn pass(&self, now: DateTime<Utc>) -> usize {
        let oldest_key = now - Duration::days(self.settings.keep_days);
        if let Err(error) = self.store.prune(oldest_key).await {
            tracing::warn!(%error, "could not prune sent nudges");
        }
        let active_since = now - Duration::days(self.settings.active_days);
        let people = match self.store.people(active_since).await {
            Ok(people) => people,
            Err(error) => {
                tracing::error!(%error, "could not list students for nudges");
                return 0;
            }
        };
        let mut sent = 0;
        for who in &people {
            match self.nudge_person(who, now).await {
                Ok(count) => sent += count,
                Err(error) => tracing::warn!(
                    tenant = %who.tenant,
                    user = %who.user,
                    %error,
                    "nudges for one student failed"
                ),
            }
        }
        sent
    }

    // the hard part of sending things on your own is not sending, its not being annoying. so the
    // room for today comes first (daily cap, quiet hours), and if there is no room we dont even
    // look.
    /// The nudges for one student. Returns how many went out.
    pub async fn nudge_person(&self, who: &Person, now: DateTime<Utc>) -> Result<usize, String> {
        let prefs = self.prefs_of(who).await?;
        let room = self.room_today(who, &prefs, now).await?;
        if room == 0 {
            return Ok(0);
        }

        let ctx = self.context(who);
        let items = self.items(&ctx, now).await;
        let memories = self.memories(&ctx).await;
        let nothing_sent = HashSet::new();
        // we need the keys first to ask the db which of them went out already, and the keys come
        // from the facts. so the facts start with an empty sent list and get the real one after.
        let facts = Facts {
            now,
            offset: self.settings.offset,
            items: &items,
            memories: &memories,
            sent: &nothing_sent,
            first_seen: self.first_seen(who).await,
        };
        let asks = self.due_asks(&facts);
        let mut keys = rules::candidate_keys(&facts, &self.settings.rules);
        keys.extend(asks.iter().map(|ask| ask.key.clone()));
        let sent = self.sent_keys(who, &keys).await?;
        let facts = Facts {
            sent: &sent,
            ..facts
        };

        let mut count = self.send_rules(who, &prefs, &facts, room).await?;
        for ask in asks {
            if count == room {
                break;
            }
            if !prefs.allows(ask.kind) || sent.contains(&ask.key) {
                continue;
            }
            if self.run_ask(who, &ctx, ask).await? {
                count += 1;
            }
        }
        Ok(count)
    }

    /// Does what the rules want, up to room nudges. Returns how many went out.
    async fn send_rules(
        &self,
        who: &Person,
        prefs: &NudgePrefs,
        facts: &Facts<'_>,
        room: usize,
    ) -> Result<usize, String> {
        let mut count = 0;
        for action in rules::all(facts, &self.settings.rules) {
            match action {
                Action::Mark(kind, keys) => self.mark_sent(who, kind, &keys).await?,
                Action::Send(nudge) => {
                    if count < room && prefs.allows(nudge.kind) {
                        self.send(who, &nudge).await?;
                        count += 1;
                    }
                }
            }
        }
        Ok(count)
    }

    /// Sends one nudge and keeps its keys.
    pub(super) async fn send(&self, who: &Person, nudge: &Nudge) -> Result<(), String> {
        self.store
            .send(who, nudge)
            .await
            .map_err(failed("sending a nudge"))
    }

    /// Keeps keys as sent without saying anything.
    pub(super) async fn mark_sent(
        &self,
        who: &Person,
        kind: NudgeKind,
        keys: &[String],
    ) -> Result<(), String> {
        self.store
            .mark_sent(who, kind, keys)
            .await
            .map_err(failed("marking nudges as sent"))
    }

    /// Which of keys went out to the student already.
    async fn sent_keys(&self, who: &Person, keys: &[String]) -> Result<HashSet<String>, String> {
        let sent = self
            .store
            .sent_keys(who, keys)
            .await
            .map_err(failed("reading sent nudge keys"))?;
        Ok(sent.into_iter().collect())
    }

    /// What the student set, or the defaults.
    async fn prefs_of(&self, who: &Person) -> Result<NudgePrefs, String> {
        let prefs = self
            .store
            .prefs(who)
            .await
            .map_err(failed("reading nudge settings"))?;
        Ok(prefs.unwrap_or_else(|| self.settings.defaults.clone()))
    }

    /// How many more nudges may go to the student now: 0 in quiet hours or once the daily cap is reached.
    async fn room_today(
        &self,
        who: &Person,
        prefs: &NudgePrefs,
        now: DateTime<Utc>,
    ) -> Result<usize, String> {
        let local = now.with_timezone(&self.settings.offset);
        let hour = u8::try_from(local.hour()).unwrap_or(0);
        if prefs.quiet_at(hour) {
            return Ok(0);
        }
        let midnight = local
            .with_time(NaiveTime::MIN)
            .single()
            .map_or(now, |moment| moment.with_timezone(&Utc));
        let sent_today = self
            .store
            .count_since(who, midnight)
            .await
            .map_err(failed("counting nudges sent today"))?;
        Ok(self.settings.daily_cap.saturating_sub(sent_today))
    }

    /// When the student first talked to Sparky. A read that fails only costs them the tips.
    async fn first_seen(&self, who: &Person) -> Option<DateTime<Utc>> {
        self.store.first_seen(who).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "could not read when a student first talked");
            None
        })
    }

    /// A private request context for one student, bounded by the ask timeout.
    fn context(&self, who: &Person) -> RequestContext {
        let mut ctx = RequestContext::new(&who.tenant, &who.user, self.settings.ask_timeout);
        ctx.visibility = Visibility::Private;
        ctx
    }

    /// Dated items from every source, from the start of the week before to the furthest any rule looks.
    async fn items(&self, ctx: &RequestContext, now: DateTime<Utc>) -> Vec<SourcedItem> {
        let rules = &self.settings.rules;
        let days_ahead = rules
            .brief_days
            .max(rules.new_item_days)
            .max(rules.start_early_days + 1);
        let from = now - Duration::days(DAYS_BACK);
        let until = now + Duration::days(days_ahead);
        let mut all = Vec::new();
        for source in &self.sources {
            match source.upcoming(ctx, from, until).await {
                Ok(items) => all.extend(items.into_iter().map(|item| (source.tool(), item))),
                Err(reason) => {
                    tracing::debug!(source = source.label(), %reason, "no items for nudges");
                }
            }
        }
        all.sort_by_key(|(_, item)| item.at);
        all
    }

    /// What Sparky remembers about the student, or nothing when memory is off.
    async fn memories(&self, ctx: &RequestContext) -> Vec<Memory> {
        let Some(memory) = &self.memory else {
            return Vec::new();
        };
        memory.recall(ctx).await.unwrap_or_else(|error| {
            tracing::warn!(%error, "could not recall memories for nudges");
            Vec::new()
        })
    }
}

/// Names the step a store error came from, for the log line of the student.
pub(super) fn failed(step: &'static str) -> impl Fn(StoreError) -> String {
    move |error| format!("{step}: {error}")
}

/// Runs a pass every tick until the process ends.
pub async fn run_nudges(nudger: Arc<Nudger>, every: StdDuration) {
    let mut tick = tokio::time::interval(every);
    loop {
        tick.tick().await;
        let sent = nudger.pass(Utc::now()).await;
        if sent > 0 {
            tracing::info!(sent, "nudges sent");
        }
    }
}
