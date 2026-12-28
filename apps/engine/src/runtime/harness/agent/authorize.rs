//! Asking the policy about every tool call before anything runs.

// the model only ever proposes a call. this file is where we decide if it really happens.

use super::Agent;
use super::run::Run;
use crate::core::types::conversation::message::{Message, ToolCall};
use crate::core::types::safety::policy::{
    ConfirmationRequest, Decision, PendingAction, ProposedAction,
};
use crate::core::types::trace::TraceEvent;

/// Why no call of a step may run yet.
pub(super) enum HeldError {
    /// The caller must approve before anything runs.
    Confirm(ConfirmationRequest),
    /// The action could not be held for later approval.
    Store(String),
}

impl Agent {
    // denied calls dont stop the turn, the model just reads "denied: reason" as the result and
    // works around it. a call that needs approval does stop it, because now we are waiting on a
    // human and that could take minutes.
    /// The calls of a step that may run. Denials feed back as tool results; a confirmation stops it.
    pub(super) async fn authorize_all(
        &self,
        run: &mut Run<'_>,
        calls: &[ToolCall],
    ) -> Result<Vec<ToolCall>, HeldError> {
        let mut allowed = Vec::new();
        for call in calls {
            let Some(action) = self.proposed_action(call) else {
                // it made up a tool name. dont crash the turn, tell it the closest real names and
                // it usually fixes itself on the next step.
                let near_names = self.deps.tools.unknown(&call.name);
                run.new_turns
                    .push(Message::tool_result(&call.id, &call.name, near_names));
                continue;
            };
            match self.decide(run, &action).await {
                Decision::Allow => allowed.push(call.clone()),
                Decision::Deny { reason } => {
                    let denied = format!("denied: {reason}");
                    run.new_turns
                        .push(Message::tool_result(&call.id, &call.name, denied));
                }
                Decision::Confirm(request) => {
                    self.hold(run, call, action, &request).await?;
                    return Err(HeldError::Confirm(request));
                }
            }
        }
        Ok(allowed)
    }

    /// The action a call stands for, or None when there is no tool of that name.
    fn proposed_action(&self, call: &ToolCall) -> Option<ProposedAction> {
        let definition = self.deps.tools.get(&call.name)?.definition();
        Some(ProposedAction {
            tool: call.name.clone(),
            risk: definition.risk,
            arguments: call.arguments.clone(),
            private: definition.private,
        })
    }

    /// Asks the policy about one action and puts its decision on the trace.
    async fn decide(&self, run: &Run<'_>, action: &ProposedAction) -> Decision {
        let decision = self.deps.policy.authorize(run.ctx, action).await;
        self.deps.trace.emit(
            run.ctx,
            TraceEvent::PolicyDecision {
                step: run.steps,
                tool: action.tool.clone(),
                decision: decision.clone(),
            },
        );
        decision
    }

    /// Keeps an action until the caller approves it, when there is a store for that.
    async fn hold(
        &self,
        run: &Run<'_>,
        call: &ToolCall,
        action: ProposedAction,
        request: &ConfirmationRequest,
    ) -> Result<(), HeldError> {
        let Some(store) = &self.deps.confirmations else {
            return Ok(());
        };
        let pending = PendingAction {
            call_id: call.id.clone(),
            action,
        };
        store
            .hold(
                run.ctx,
                request.token,
                &pending,
                &request.payload_hash,
                self.config.confirmation_ttl,
            )
            .await
            .map_err(|error| HeldError::Store(error.to_string()))
    }
}
