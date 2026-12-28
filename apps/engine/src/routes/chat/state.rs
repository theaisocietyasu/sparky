//! What the chat and conversation routes read, and the checks they share.

use std::sync::Arc;
use std::time::Duration;

use axum::http::StatusCode;
use axum::response::Response;
use tokio::sync::Semaphore;

use crate::core::traits::conversation::ConversationStore;
use crate::core::traits::safety::confirmation::ConfirmationStore;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::core::types::tools::canvas::feed_in;
use crate::routes::failure::refuse;
use crate::routes::gate::{Gate, RateLimiter};
use crate::routes::home::HomeRules;
use crate::runtime::harness::agent::Agent;

/// What the chat and conversation routes need.
#[derive(Clone)]
pub struct ChatState {
    /// Tells who is calling.
    pub gate: Gate,
    /// Per-user request limit.
    pub rate_limit: RateLimiter,
    /// The agent.
    pub agent: Agent,
    /// To create the conversation row before the run.
    pub conversations: Option<Arc<dyn ConversationStore>>,
    /// Where actions wait for approval.
    pub confirmations: Option<Arc<dyn ConfirmationStore>>,
    /// Per-request wall-clock budget.
    pub request_budget: Duration,
    /// Tenant used when the client sends none (single-guild deployments).
    pub default_tenant: String,
    /// One permit per turn allowed to run at once.
    pub turns: Arc<Semaphore>,
    /// Longest a turn waits for a permit.
    pub turn_wait: Duration,
    /// What a message may carry.
    pub attachments: AttachmentRules,
    /// What the web conversation list and view show.
    pub web_lists: WebLists,
    /// The welcome and thread rules of the home chat.
    pub home: HomeRules,
    /// Saves a Canvas feed link pasted in chat. None when Canvas is off.
    pub canvas: Option<PastedFeeds>,
}

impl ChatState {
    /// The tenant a request runs in: the one it sent, or the configured guild.
    pub fn tenant(&self, sent: Option<String>) -> String {
        sent.unwrap_or_else(|| self.default_tenant.clone())
    }

    /// The conversation store, or the 501 that says there is none.
    pub fn require_conversations(&self) -> Result<Arc<dyn ConversationStore>, Response> {
        self.conversations.clone().ok_or_else(|| {
            refuse(
                StatusCode::NOT_IMPLEMENTED,
                "this engine keeps no conversations",
            )
        })
    }

    /// The store of held actions, or the 501 that says there is none.
    pub fn require_confirmations(&self) -> Result<Arc<dyn ConfirmationStore>, Response> {
        self.confirmations.clone().ok_or_else(|| {
            refuse(
                StatusCode::NOT_IMPLEMENTED,
                "this engine holds no confirmations",
            )
        })
    }
}

/// How many attachments of one message are read, and what they mean with no words beside them.
#[derive(Debug, Clone)]
pub struct AttachmentRules {
    /// Images of one message sent to the model.
    pub max_images: usize,
    /// Files of one message opened in the sandbox.
    pub max_files: usize,
    /// Largest file opened in the sandbox, in bytes.
    pub max_file_bytes: u64,
    /// The question an empty message carrying attachments stands for.
    pub question_without_text: String,
}

/// Bounds of the web conversation list and view.
#[derive(Debug, Clone, Copy)]
pub struct WebLists {
    /// Conversations listed.
    pub conversations: usize,
    /// Messages one conversation shows.
    pub turns: usize,
    /// Characters a title keeps.
    pub title_chars: usize,
}

/// Where a Canvas feed link pasted in chat is saved, and what replaces it in the message.
#[derive(Clone)]
pub struct PastedFeeds {
    /// Where links are kept.
    pub feeds: Arc<dyn CanvasFeeds>,
    /// Hosts a link may point at.
    pub hosts: Vec<String>,
    /// Text in place of a saved link.
    pub saved_line: String,
    /// Text in place of a link that could not be saved.
    pub save_failed_line: String,
}

impl PastedFeeds {
    /// The message with a feed link in it saved for user and replaced.
    pub async fn take_from(&self, message: &mut String, user: &str) {
        let Some((raw, link)) = feed_in(message, &self.hosts) else {
            return;
        };
        let replacement = match self.feeds.save(user, &link).await {
            Ok(()) => &self.saved_line,
            Err(error) => {
                tracing::error!(%error, "could not keep a Canvas feed link pasted in chat");
                &self.save_failed_line
            }
        };
        *message = message.replace(&raw, replacement);
    }
}
