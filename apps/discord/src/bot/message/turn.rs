//! One streamed turn, shown as a single message edited in place.

// one message per question. first it says "working on it", then it shows the steps, then the
// draft, and at the end it turns into the answer. so the channel gets one message and not ten.

use std::time::Instant;

use serenity::all::Context;
use tokio::sync::mpsc::UnboundedReceiver;
use tracing::Instrument;

use super::destination::Destination;
use super::live_card::LiveCard;
use crate::bot::{Handler, error_kind, span_text};
use crate::core::types::{AnalyticsEvent, ChatRequest, ChatResponse, EngineError, Update};
use crate::render::card::{self, Pacer, Steps};
use crate::render::components;
use crate::render::reply;

/// One question on its way to an answer.
pub(super) struct Turn {
    /// What the engine is asked.
    pub(super) request: ChatRequest,
    /// Gets the session id, the answer, and how it ended.
    pub(super) span: tracing::Span,
    /// Where it was asked, as analytics names it.
    pub(super) place: &'static str,
}

impl Turn {
    /// A product event for the asker, in the guild and channel of the request.
    fn event(&self, name: &'static str) -> AnalyticsEvent {
        AnalyticsEvent::new(name, &self.request.user_id)
            .with("guild_id", self.request.tenant_id.as_str())
            .with("channel_id", self.request.channel_id.as_str())
    }
}

impl Handler {
    /// Runs the turn against the engine and shows it in destination, from first step to answer.
    pub(super) async fn run_turn(&self, ctx: &Context, destination: &Destination, turn: Turn) {
        let started = Instant::now();
        let limit = self.max_message_chars;
        let live_card = LiveCard::post(ctx, destination, card::thinking(&[], None, limit, 0)).await;
        let mut steps = Steps::default();
        match self.stream_turn(&turn, &live_card, &mut steps).await {
            Ok(response) => {
                self.record_answer(&turn, &response, started);
                let messages = card::answer(&steps.lines(), &response, limit);
                let mut rows = components::rows_for(&response);
                if response.confirmation.is_none()
                    && let Ok(user) = turn.request.user_id.parse::<u64>()
                {
                    rows.push(components::feedback_row(response.request_id, user));
                }
                live_card.finish(messages, &rows).await;
            }
            Err(error) => {
                self.record_turn_failure(&turn, &error);
                let text = card::failed(&steps.lines(), &reply::failure(&error), limit);
                live_card.finish(vec![text], &[]).await;
            }
        }
    }

    // two things at once: one reads the stream from the engine, the other one paints it into
    // discord. they talk over a channel, so a slow discord edit never slows down the reading.
    async fn stream_turn(
        &self,
        turn: &Turn,
        live_card: &LiveCard<'_>,
        steps: &mut Steps,
    ) -> Result<ChatResponse, EngineError> {
        let (update_sender, updates) = tokio::sync::mpsc::unbounded_channel();
        let ((), outcome) = tokio::join!(
            self.engine
                .chat_stream(&turn.request, update_sender)
                .instrument(turn.span.clone()),
            self.show_progress(updates, live_card, steps)
        );
        outcome.unwrap_or_else(|| {
            tracing::error!(user = %turn.request.user_id, "stream ended with no outcome");
            Err(EngineError::Transport("no answer".into()))
        })
    }

    // discord limits how often you can edit a message. so we collect what changed and only paint
    // every edit_every, no matter how fast the engine sends.
    /// Collects steps while the turn runs and edits the card at most once per edit_every.
    async fn show_progress(
        &self,
        mut updates: UnboundedReceiver<Update>,
        live_card: &LiveCard<'_>,
        steps: &mut Steps,
    ) -> Option<Result<ChatResponse, EngineError>> {
        let mut outcome = None;
        let mut pacer = Pacer::new(self.edit_every, Instant::now());
        // The spinner frame advances once per progress edit.
        let mut frame = 0usize;
        loop {
            let wait = pacer.wait(Instant::now()).filter(|_| outcome.is_none());
            tokio::select! {
                update = updates.recv() => match update {
                    None => break,
                    Some(Update::Progress(progress)) => pacer.mark(steps.apply(&progress)),
                    Some(Update::Answer(answer)) => outcome = Some(Ok(*answer)),
                    Some(Update::Failed(error)) => outcome = Some(Err(error)),
                },
                () = tokio::time::sleep(wait.unwrap_or_default()), if wait.is_some() => {
                    if live_card.is_posted() {
                        frame = frame.wrapping_add(1);
                        let limit = self.max_message_chars;
                        let text = card::thinking(&steps.lines(), steps.draft(), limit, frame);
                        live_card.update(text).await;
                    }
                    pacer.flushed(Instant::now());
                }
            }
        }
        outcome
    }

    fn record_answer(&self, turn: &Turn, response: &ChatResponse, started: Instant) {
        let conversation_id = response.conversation_id.to_string();
        let shown = span_text(&response.text);
        turn.span.record("session.id", conversation_id.as_str());
        turn.span.record("sparky.output", shown.as_str());
        turn.span.record("output.value", shown.as_str());
        turn.span.record("otel.status_code", "OK");
        let latency_ms = u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.record(
            turn.event("discord_answer")
                .with("$session_id", conversation_id.as_str())
                .with("conversation_id", conversation_id)
                .with("status", response.status.as_str())
                .with("latency_ms", latency_ms)
                .with("chars", response.text.chars().count())
                .with("place", turn.place),
        );
        tracing::info!(
            request_id = %response.request_id,
            status = %response.status,
            user = %turn.request.user_id,
            "answered"
        );
    }

    fn record_turn_failure(&self, turn: &Turn, error: &EngineError) {
        turn.span.record("otel.status_code", "ERROR");
        turn.span
            .record("otel.status_message", error.to_string().as_str());
        tracing::error!(%error, user = %turn.request.user_id, "engine call failed");
        self.record(
            turn.event("discord_error")
                .with("stage", "chat")
                .with("kind", error_kind(error))
                .with("place", turn.place),
        );
    }
}
