//! What the guardrail does to a response before anyone reads it.

use super::Agent;
use super::conclude::Stop;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::safety::guardrail::{Stage, Verdict};
use crate::core::types::trace::{RunStatus, TraceEvent};

/// What is left of a response after the guardrail read it.
pub(super) enum Guarded {
    /// The response proceeds with this text: as written, or redacted.
    Text(String),
    /// The response is refused and the run stops here.
    Blocked(Stop),
}

impl Agent {
    /// Checks a response against the guardrail. A block ends the run; a redaction rewrites the text.
    pub(super) async fn guard(
        &self,
        ctx: &RequestContext,
        step: u32,
        stage: Stage,
        text: &str,
    ) -> Guarded {
        let Some(guardrail) = self.deps.guardrail.as_ref() else {
            return Guarded::Text(text.to_owned());
        };
        // A step that only calls tools wrote nothing to check.
        if stage == Stage::Capability && text.trim().is_empty() {
            return Guarded::Text(text.to_owned());
        }
        match guardrail.check(ctx, stage, text).await {
            Verdict::Pass => Guarded::Text(text.to_owned()),
            Verdict::Block {
                replacement,
                reason,
            } => {
                tracing::warn!(
                    stage = stage.as_str(),
                    reason,
                    "guardrail blocked a response"
                );
                self.deps.trace.emit(
                    ctx,
                    TraceEvent::GuardrailBlocked {
                        step,
                        stage,
                        reason,
                    },
                );
                Guarded::Blocked(Stop::new(RunStatus::Blocked, replacement))
            }
            Verdict::Redact { text, reason } => {
                tracing::info!(
                    stage = stage.as_str(),
                    reason,
                    "guardrail redacted a response"
                );
                self.deps.trace.emit(
                    ctx,
                    TraceEvent::GuardrailRedacted {
                        step,
                        stage,
                        reason,
                    },
                );
                Guarded::Text(text)
            }
        }
    }
}
