//! Reminders and notifications in the SQLite file, their text sealed at rest.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Duration, Utc};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, Sqlite, SqlitePool, Transaction};
use uuid::Uuid;

use super::column::{read_stamp, row_limit, stamp};
use super::home::{self, Delivery};
use super::seal::{Seal, Sealed};
use crate::core::traits::reminder::ReminderStore;
use crate::core::types::reminder::{NewReminder, Notification, Outgoing, Reminder, Repeat};
use crate::core::types::store::StoreError;

/// The kind of a notification a reminder makes.
const REMINDER: &str = "reminder";

/// Most reminders one fire call moves on.
const FIRE_BATCH: i64 = 500;

/// How many reminders a student may keep and how long notifications stay.
#[derive(Debug, Clone, Copy)]
pub struct ReminderLimits {
    /// Most reminders one student keeps at once.
    pub max_per_user: usize,
    /// Days a notification stays after it is made.
    pub keep_days: u32,
}

/// Reminders and notifications held in the SQLite file.
pub struct SqliteReminders {
    pool: SqlitePool,
    seal: Seal,
    limits: ReminderLimits,
}

impl SqliteReminders {
    /// Wraps a pool, the seal the text is kept under, and the limits.
    pub fn new(pool: SqlitePool, seal: Seal, limits: ReminderLimits) -> Self {
        Self { pool, seal, limits }
    }

    /// The text of a row in clear.
    fn read_text(&self, row: &SqliteRow) -> Result<String, StoreError> {
        let sealed = Sealed::read(row)?;
        Ok(self.open_or_placeholder(&sealed))
    }

    /// The text in clear, or a placeholder when the seal does not open it.
    fn open_or_placeholder(&self, sealed: &Sealed) -> String {
        self.seal.open(sealed).unwrap_or_else(|| {
            tracing::warn!("a sealed reminder does not open");
            "(a reminder that could not be read)".to_owned()
        })
    }

    /// The reminder a row holds.
    fn read_reminder(&self, row: &SqliteRow) -> Result<Reminder, StoreError> {
        Ok(Reminder {
            id: row.try_get("id")?,
            text: self.read_text(row)?,
            due_at: read_stamp(row, "due_at")?,
            repeat: read_repeat(row)?,
        })
    }

    /// The notification a row holds.
    fn read_notification(&self, row: &SqliteRow) -> Result<Notification, StoreError> {
        let read_at: Option<String> = row.try_get("read_at")?;
        let helpful: Option<i64> = row.try_get("helpful")?;
        Ok(Notification {
            id: row.try_get("id")?,
            text: self.read_text(row)?,
            created_at: read_stamp(row, "created_at")?,
            read: read_at.is_some(),
            kind: row.try_get("kind")?,
            helpful: helpful.map(|vote| vote != 0),
        })
    }

    /// Whether the student already keeps as many reminders as allowed.
    async fn is_full(&self, tenant: &str, user: &str) -> Result<bool, StoreError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM reminders WHERE tenant_id = ? AND user_id = ?",
        )
        .bind(tenant)
        .bind(user)
        .fetch_one(&self.pool)
        .await?;
        Ok(count >= row_limit(self.limits.max_per_user))
    }

    /// Says one due reminder to its student, then moves it to its next time or removes it.
    async fn fire_one(
        &self,
        transaction: &mut Transaction<'_, Sqlite>,
        row: &SqliteRow,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let tenant: String = row.try_get("tenant_id")?;
        let user: String = row.try_get("user_id")?;
        let sealed = Sealed::read(row)?;
        let delivery = Delivery {
            tenant: &tenant,
            user: &user,
            kind: REMINDER,
            text: &self.open_or_placeholder(&sealed),
            sealed,
            at: now,
        };
        home::deliver(transaction, delivery).await?;
        reschedule(transaction, row, now).await
    }

    /// Deletes the notifications older than we keep them.
    async fn drop_old_notifications(
        &self,
        transaction: &mut Transaction<'_, Sqlite>,
        now: DateTime<Utc>,
    ) -> Result<(), StoreError> {
        let cutoff = now - Duration::days(i64::from(self.limits.keep_days));
        sqlx::query("DELETE FROM notifications WHERE created_at < ?")
            .bind(stamp(cutoff))
            .execute(&mut **transaction)
            .await?;
        Ok(())
    }
}

/// How often the reminder in a row comes back. An unknown word reads as once.
fn read_repeat(row: &SqliteRow) -> Result<Repeat, StoreError> {
    let repeat: String = row.try_get("repeat")?;
    Ok(Repeat::parse(&repeat).unwrap_or(Repeat::Once))
}

/// Moves a reminder that fired to its next time, or removes it when it was the last one.
async fn reschedule(
    transaction: &mut Transaction<'_, Sqlite>,
    row: &SqliteRow,
    now: DateTime<Utc>,
) -> Result<(), StoreError> {
    let id: String = row.try_get("id")?;
    let due_at = read_stamp(row, "due_at")?;
    // the next one is counted from when it was due and not from now, otherwise a daily
    // 9:00 slowly drifts to 9:01, 9:02...
    let next = read_repeat(row)?.next_after(due_at, now);
    let query = match next {
        Some(next) => sqlx::query("UPDATE reminders SET due_at = ? WHERE id = ?")
            .bind(stamp(next))
            .bind(id),
        None => sqlx::query("DELETE FROM reminders WHERE id = ?").bind(id),
    };
    query.execute(&mut **transaction).await?;
    Ok(())
}

#[async_trait]
impl ReminderStore for SqliteReminders {
    async fn add(
        &self,
        tenant: &str,
        user: &str,
        reminder: &NewReminder,
    ) -> Result<Option<Reminder>, StoreError> {
        if self.is_full(tenant, user).await? {
            return Ok(None);
        }
        let sealed = self.seal.seal("the reminder", &reminder.text)?;
        let id = Uuid::new_v4().simple().to_string();
        sqlx::query(
            "INSERT INTO reminders (id, tenant_id, user_id, nonce, sealed, due_at, repeat, created_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(&id)
        .bind(tenant)
        .bind(user)
        .bind(sealed.nonce)
        .bind(sealed.bytes)
        .bind(stamp(reminder.due_at))
        .bind(reminder.repeat.as_str())
        .bind(stamp(Utc::now()))
        .execute(&self.pool)
        .await?;
        Ok(Some(Reminder {
            id,
            text: reminder.text.clone(),
            due_at: reminder.due_at,
            repeat: reminder.repeat,
        }))
    }

    async fn list(&self, tenant: &str, user: &str) -> Result<Vec<Reminder>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, nonce, sealed, due_at, repeat FROM reminders \
             WHERE tenant_id = ? AND user_id = ? ORDER BY due_at",
        )
        .bind(tenant)
        .bind(user)
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(|row| self.read_reminder(row)).collect()
    }

    async fn cancel(&self, tenant: &str, user: &str, id: &str) -> Result<bool, StoreError> {
        let done =
            sqlx::query("DELETE FROM reminders WHERE tenant_id = ? AND user_id = ? AND id = ?")
                .bind(tenant)
                .bind(user)
                .bind(id)
                .execute(&self.pool)
                .await?;
        Ok(done.rows_affected() > 0)
    }

    // there is no timer per reminder. every 30 seconds we ask "whats due by now". simple, and it
    // survives a restart: if the engine was off at 9:00, the reminder goes out when its back
    // instead of never.
    async fn fire(&self, now: DateTime<Utc>) -> Result<usize, StoreError> {
        let mut transaction = self.pool.begin().await?;
        let due = sqlx::query(
            "SELECT id, tenant_id, user_id, nonce, sealed, due_at, repeat FROM reminders \
             WHERE due_at <= ? ORDER BY due_at LIMIT ?",
        )
        .bind(stamp(now))
        .bind(FIRE_BATCH)
        .fetch_all(&mut *transaction)
        .await?;
        for row in &due {
            self.fire_one(&mut transaction, row, now).await?;
        }
        self.drop_old_notifications(&mut transaction, now).await?;
        transaction.commit().await?;
        Ok(due.len())
    }

    async fn notifications(
        &self,
        tenant: &str,
        user: &str,
        limit: usize,
    ) -> Result<Vec<Notification>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, nonce, sealed, created_at, read_at, kind, helpful FROM notifications \
             WHERE tenant_id = ? AND user_id = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(tenant)
        .bind(user)
        .bind(row_limit(limit))
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(|row| self.read_notification(row)).collect()
    }

    async fn mark_all_read(&self, tenant: &str, user: &str) -> Result<(), StoreError> {
        sqlx::query(
            "UPDATE notifications SET read_at = ? \
             WHERE tenant_id = ? AND user_id = ? AND read_at IS NULL",
        )
        .bind(stamp(Utc::now()))
        .bind(tenant)
        .bind(user)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    // the engine cant send discord messages, only the bot can. so the bot comes by, takes what is
    // waiting, sends it, and tells us which ones went out. if it dies in the middle they are
    // simply still waiting.
    async fn outgoing(&self, limit: usize) -> Result<Vec<Outgoing>, StoreError> {
        let rows = sqlx::query(
            "SELECT id, user_id, nonce, sealed FROM notifications \
             WHERE sent_at IS NULL ORDER BY created_at LIMIT ?",
        )
        .bind(row_limit(limit))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(Outgoing {
                    id: row.try_get("id")?,
                    user_id: row.try_get("user_id")?,
                    text: self.read_text(row)?,
                })
            })
            .collect()
    }

    async fn mark_sent(&self, ids: &[String]) -> Result<(), StoreError> {
        let at = stamp(Utc::now());
        for id in ids {
            sqlx::query("UPDATE notifications SET sent_at = ? WHERE id = ? AND sent_at IS NULL")
                .bind(&at)
                .bind(id)
                .execute(&self.pool)
                .await?;
        }
        Ok(())
    }
}

/// Fires due reminders every tick until the process ends.
pub async fn run_reminders(store: Arc<SqliteReminders>, every: std::time::Duration) {
    let mut tick = tokio::time::interval(every);
    loop {
        tick.tick().await;
        match store.fire(Utc::now()).await {
            Ok(0) => {}
            Ok(fired) => tracing::info!(fired, "reminders fired"),
            Err(error) => tracing::error!(%error, "could not fire reminders"),
        }
    }
}
