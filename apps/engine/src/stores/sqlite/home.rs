//! The home conversation of each student: the reminders and nudges Sparky sends land there as its messages.

// every student has one home chat where sparky writes first. reminders and nudges land there as
// normal messages, so when you answer "done!" the model can see what you are talking about.

use chrono::{DateTime, Utc};
use sqlx::{Sqlite, Transaction};
use uuid::Uuid;

use super::column::stamp;
use super::seal::Sealed;
use crate::core::types::conversation::message::{Message, Notice};
use crate::core::types::conversation::{Visibility, WEB_CHANNEL, home_id};
use crate::core::types::store::StoreError;

/// Something Sparky says first, to one student.
pub(super) struct Delivery<'a> {
    /// The organization of the student.
    pub tenant: &'a str,
    /// The student.
    pub user: &'a str,
    /// What made it: reminder, or the kind of a nudge.
    pub kind: &'a str,
    /// The text in clear, for the message.
    pub text: &'a str,
    /// The same text sealed, for the notification.
    pub sealed: Sealed,
    /// When it is said.
    pub at: DateTime<Utc>,
}

/// Keeps the delivery as a notification, and as a message of Sparky in the home conversation.
pub(super) async fn deliver(
    transaction: &mut Transaction<'_, Sqlite>,
    delivery: Delivery<'_>,
) -> Result<(), StoreError> {
    let notice = Notice {
        id: Uuid::new_v4().simple().to_string(),
        kind: delivery.kind.to_owned(),
    };
    let message = Message::notice(delivery.text, notice.clone());
    insert_notification(transaction, &notice.id, &delivery).await?;
    ensure_home(transaction, &delivery).await?;
    insert_message(transaction, &message, &delivery).await
}

/// The row the bot sends and the web app lists.
async fn insert_notification(
    transaction: &mut Transaction<'_, Sqlite>,
    id: &str,
    delivery: &Delivery<'_>,
) -> Result<(), StoreError> {
    sqlx::query(
        "INSERT INTO notifications (id, tenant_id, user_id, nonce, sealed, created_at, kind) \
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(delivery.tenant)
    .bind(delivery.user)
    .bind(&delivery.sealed.nonce)
    .bind(&delivery.sealed.bytes)
    .bind(stamp(delivery.at))
    .bind(delivery.kind)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Makes the home conversation when it is missing. An existing one keeps its updated_at.
async fn ensure_home(
    transaction: &mut Transaction<'_, Sqlite>,
    delivery: &Delivery<'_>,
) -> Result<(), StoreError> {
    let at = stamp(delivery.at);
    sqlx::query(
        "INSERT INTO conversations \
         (id, tenant_id, user_id, channel_id, visibility, created_at, updated_at) \
         VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT (id) DO NOTHING",
    )
    .bind(home_id(delivery.tenant, delivery.user).to_string())
    .bind(delivery.tenant)
    .bind(delivery.user)
    .bind(WEB_CHANNEL)
    .bind(Visibility::Private.as_str())
    .bind(&at)
    .bind(&at)
    .execute(&mut **transaction)
    .await?;
    Ok(())
}

/// Adds the message to the home conversation.
async fn insert_message(
    transaction: &mut Transaction<'_, Sqlite>,
    message: &Message,
    delivery: &Delivery<'_>,
) -> Result<(), StoreError> {
    let content =
        serde_json::to_string(message).map_err(|error| StoreError::Database(error.to_string()))?;
    sqlx::query(
        "INSERT INTO messages (conversation_id, role, content, covers, created_at) \
         VALUES (?, 'assistant', ?, NULL, ?)",
    )
    .bind(home_id(delivery.tenant, delivery.user).to_string())
    .bind(content)
    .bind(stamp(delivery.at))
    .execute(&mut **transaction)
    .await?;
    Ok(())
}
