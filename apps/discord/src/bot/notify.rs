//! Sends due reminders as direct messages: polls the engine, messages each student, says which went.

use std::sync::Arc;
use std::time::Duration;

use serenity::all::{CreateMessage, Http, UserId};

use crate::core::types::{EngineError, Outgoing, SentRequest};
use crate::engine::client::EngineClient;

/// Discord error code for a user who does not accept direct messages from the bot.
const CANNOT_MESSAGE: isize = 50_007;

/// The direct message one notification becomes.
pub fn message_text(text: &str) -> String {
    format!("\u{23f0} Reminder: {text}")
}

/// Polls every tick until the process ends.
pub async fn run(engine: EngineClient, http: Arc<Http>, every: Duration) {
    let mut tick = tokio::time::interval(every);
    loop {
        tick.tick().await;
        if let Err(error) = deliver_waiting(&engine, &http).await {
            tracing::warn!(%error, "could not deliver reminders");
        }
    }
}

/// Sends what is waiting and reports the ids that are done.
async fn deliver_waiting(engine: &EngineClient, http: &Http) -> Result<(), EngineError> {
    let waiting = engine.fetch_outgoing().await?.notifications;
    if waiting.is_empty() {
        return Ok(());
    }
    let mut done = Vec::new();
    for notification in &waiting {
        if deliver(http, notification).await {
            done.push(notification.id.clone());
        }
    }
    tracing::info!(
        waiting = waiting.len(),
        done = done.len(),
        "reminders delivered"
    );
    engine.mark_sent(&SentRequest { ids: done }).await
}

/// Whether the notification is done with: sent, or never sendable to this user.
async fn deliver(http: &Http, notification: &Outgoing) -> bool {
    let Ok(user_id) = notification.user_id.parse::<u64>() else {
        tracing::warn!("a notification has no Discord user");
        return true;
    };
    let channel = match UserId::new(user_id).create_dm_channel(http).await {
        Ok(channel) => channel,
        Err(error) => return is_hopeless(&error),
    };
    let message = CreateMessage::new().content(message_text(&notification.text));
    match channel.send_message(http, message).await {
        Ok(_) => true,
        Err(error) => is_hopeless(&error),
    }
}

// two kinds of failing. dms are closed: that wont change, so drop it. anything else: probably
// just discord having a moment, so leave it there and try again on the next round.
/// Whether a failed send will never succeed, so it is not tried again.
fn is_hopeless(error: &serenity::Error) -> bool {
    if let serenity::Error::Http(serenity::all::HttpError::UnsuccessfulRequest(reply)) = error
        && reply.error.code == CANNOT_MESSAGE
    {
        tracing::info!("a student does not accept direct messages; reminder dropped");
        return true;
    }
    tracing::warn!(%error, "could not send a reminder; it is tried again");
    false
}
