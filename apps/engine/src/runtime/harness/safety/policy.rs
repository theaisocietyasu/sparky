//! The configurable RiskPolicy and payload hashing for confirmations.

// every tool has a risk: reading something public -> reading your own account -> preparing
// something -> posting it -> deleting it. this file turns that risk plus who is asking and where
// into yes, no, or ask first.
//
// why not just tell the model in the prompt "dont delete things"? because a prompt is a
// suggestion. text inside a web page can talk the model into anything, but it cant talk its way
// past an if statement.

use std::hash::{DefaultHasher, Hash, Hasher};

use async_trait::async_trait;
use serde_json::Value;
use uuid::Uuid;

use crate::core::config;
use crate::core::traits::safety::policy::Policy;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::Visibility;
use crate::core::types::safety::policy::{ConfirmationRequest, Decision, ProposedAction};
use crate::core::types::tools::RiskClass;

/// What the policy allows, denies, and holds. Comes from the policy configuration section.
#[derive(Debug, Clone)]
pub struct RiskPolicy {
    write_roles: Vec<String>,
    allow_authenticated_reads: bool,
    confirm_from: RiskClass,
}

impl Default for RiskPolicy {
    fn default() -> Self {
        Self::from(&config::Policy::default())
    }
}

impl From<&config::Policy> for RiskPolicy {
    fn from(config: &config::Policy) -> Self {
        Self::new(
            config.write_roles.clone(),
            config.allow_authenticated_reads,
            config.confirm_from,
        )
    }
}

impl RiskPolicy {
    /// Builds the policy over its role and risk gates.
    pub fn new(
        write_roles: Vec<String>,
        allow_authenticated_reads: bool,
        confirm_from: RiskClass,
    ) -> Self {
        Self {
            write_roles,
            allow_authenticated_reads,
            confirm_from,
        }
    }

    /// Whether the roles of the request include one that may run write-class tools.
    fn may_write(&self, ctx: &RequestContext) -> bool {
        self.write_roles.iter().any(|role| ctx.has_role(role))
    }

    /// Why the policy refuses an action, or None when nothing speaks against it.
    fn refusal(&self, ctx: &RequestContext, action: &ProposedAction) -> Option<String> {
        let tool = &action.tool;
        let in_public = ctx.visibility != Visibility::Private;
        if action.risk == RiskClass::Forbidden {
            return Some(format!("`{tool}` is forbidden"));
        }
        // A private tool runs only in a private turn, whatever the other gates allow.
        if action.private && in_public {
            return Some(format!("`{tool}` runs only in a direct message"));
        }
        let reads_account = action.risk == RiskClass::ReadAuthenticated;
        if reads_account && in_public && !self.allow_authenticated_reads {
            return Some("authenticated reads run only in a direct message".to_owned());
        }
        let writes = action.risk >= RiskClass::ExternalWrite;
        if writes && self.write_roles.is_empty() {
            return Some(format!("`{tool}` is disabled: no role may run write tools"));
        }
        if writes && !self.may_write(ctx) {
            let roles = self.write_roles.join(", ");
            return Some(format!("`{tool}` requires one of these roles: {roles}"));
        }
        None
    }
}

/// What a person is asked to approve, pinned to exactly these arguments.
fn confirmation(action: &ProposedAction) -> ConfirmationRequest {
    let warning = if action.risk == RiskClass::Destructive {
        "This cannot be undone."
    } else {
        "This posts or submits externally."
    };
    ConfirmationRequest {
        token: Uuid::new_v4(),
        tool: action.tool.clone(),
        payload_hash: payload_hash(&action.arguments),
        summary: format!("Run `{}` with {}. {warning}", action.tool, action.arguments),
    }
}

#[async_trait]
impl Policy for RiskPolicy {
    // first the reasons to say no, checked one by one. only what makes it past all of them gets
    // to the question if a human should confirm.
    async fn authorize(&self, ctx: &RequestContext, action: &ProposedAction) -> Decision {
        if let Some(reason) = self.refusal(ctx, action) {
            return Decision::Deny { reason };
        }
        if action.risk >= self.confirm_from {
            return Decision::Confirm(confirmation(action));
        }
        Decision::Allow
    }
}

// you approve "post hello", so exactly "post hello" should run and nothing else. the hash pins
// the approval to those arguments.
/// Stable hash of the canonical JSON of arguments. A changed payload needs a new confirmation.
pub fn payload_hash(arguments: &Value) -> String {
    // Without preserve_order, serde_json serializes map keys in sorted order.
    let canonical = arguments.to_string();
    let mut hasher = DefaultHasher::new();
    canonical.hash(&mut hasher);
    format!("{:016x}", hasher.finish())
}
