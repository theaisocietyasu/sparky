//! Nudges in the SQLite file: what was said, what each student set, and the notifications they become.

use std::collections::HashSet;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, Sqlite, SqlitePool, Transaction};

use super::column::{parse_stamp, row_limit, stamp};
use super::home::{self, Delivery};
use super::seal::{Seal, Sealed};
use crate::core::traits::nudge::NudgeStore;
use crate::core::types::conversation::home_id;
use crate::core::types::nudge::{Nudge, NudgeKind, NudgePrefs, Person};
use crate::core::types::store::StoreError;

/// Nudges held in the SQLite file, their text sealed like reminders.
pub struct SqliteNudges {
    pool: SqlitePool,
    seal: Seal,
}

impl SqliteNudges {
    /// Wraps a pool and the seal notification text is kept under.
    pub fn new(pool: SqlitePool, seal: Seal) -> Self {
        Self { pool, seal }
    }
}

/// The off column: kind values joined by commas.
fn off_column(off: &[NudgeKind]) -> String {
    off.iter()
        .map(|kind| kind.as_str())
        .collect::<Vec<_>>()
        .join(",")
}

/// The hour in a column, an out of range value moved to 0.
fn read_hour(row: &SqliteRow, column: &str) -> Result<u8, StoreError> {
    let value: i64 = row.try_get(column)?;
    let hour = u8::try_from(value)
        .ok()
        .filter(|hour| *hour < 24)
        .unwrap_or(0);
    Ok(hour)
}

/// Writes down that these keys were said, so the same thing is not said twice.
async fn insert_sent_keys(
    transaction: &mut Transaction<'_, Sqlite>,
    who: &Person,
    kind: NudgeKind,
    keys: &[String],
) -> Result<(), StoreError> {
    let now = stamp(Utc::now());
    for key in keys {
        sqlx::query(
            "INSERT OR IGNORE INTO nudges_sent (tenant_id, user_id, key, kind, created_at) \
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(&who.tenant)
        .bind(&who.user)
        .bind(key)
        .bind(kind.as_str())
        .bind(&now)
        .execute(&mut **transaction)
        .await?;
    }
    Ok(())
}

#[async_trait]
impl NudgeStore for SqliteNudges {
    async fn people(&self, since: DateTime<Utc>) -> Result<Vec<Person>, StoreError> {
        let rows = sqlx::query(
            "SELECT tenant_id, user_id, max(updated_at) AS latest FROM conversations \
             WHERE visibility = 'private' AND updated_at >= ? \
             GROUP BY tenant_id, user_id ORDER BY latest DESC",
        )
        .bind(stamp(since))
        .fetch_all(&self.pool)
        .await?;
        // Newest first, so the first tenant seen for a user is their latest.
        let mut seen: HashSet<String> = HashSet::new();
        let mut people = Vec::new();
        for row in &rows {
            let user: String = row.try_get("user_id")?;
            if !seen.insert(user.clone()) {
                continue;
            }
            people.push(Person {
                tenant: row.try_get("tenant_id")?,
                user,
            });
        }
        Ok(people)
    }

    async fn first_seen(&self, who: &Person) -> Result<Option<DateTime<Utc>>, StoreError> {
        let first: Option<String> = sqlx::query_scalar(
            "SELECT min(created_at) FROM conversations WHERE tenant_id = ? AND user_id = ? AND id != ?",
        )
        .bind(&who.tenant)
        .bind(&who.user)
        .bind(home_id(&who.tenant, &who.user).to_string())
        .fetch_one(&self.pool)
        .await?;
        first.as_deref().map(parse_stamp).transpose()
    }

    async fn prefs(&self, who: &Person) -> Result<Option<NudgePrefs>, StoreError> {
        let row = sqlx::query(
            "SELECT quiet_start, quiet_end, off FROM nudge_prefs WHERE tenant_id = ? AND user_id = ?",
        )
        .bind(&who.tenant)
        .bind(&who.user)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let off: String = row.try_get("off")?;
        Ok(Some(NudgePrefs {
            quiet_start: read_hour(&row, "quiet_start")?,
            quiet_end: read_hour(&row, "quiet_end")?,
            off: off.split(',').filter_map(NudgeKind::parse).collect(),
        }))
    }

    async fn set_prefs(&self, who: &Person, prefs: &NudgePrefs) -> Result<(), StoreError> {
        sqlx::query(
            "INSERT INTO nudge_prefs (tenant_id, user_id, quiet_start, quiet_end, off, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?) \
             ON CONFLICT (tenant_id, user_id) DO UPDATE SET quiet_start = excluded.quiet_start, \
             quiet_end = excluded.quiet_end, off = excluded.off, updated_at = excluded.updated_at",
        )
        .bind(&who.tenant)
        .bind(&who.user)
        .bind(i64::from(prefs.quiet_start))
        .bind(i64::from(prefs.quiet_end))
        .bind(off_column(&prefs.off))
        .bind(stamp(Utc::now()))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn sent_keys(&self, who: &Person, keys: &[String]) -> Result<Vec<String>, StoreError> {
        let mut found = Vec::new();
        for key in keys {
            let hit = sqlx::query(
                "SELECT 1 FROM nudges_sent WHERE tenant_id = ? AND user_id = ? AND key = ?",
            )
            .bind(&who.tenant)
            .bind(&who.user)
            .bind(key)
            .fetch_optional(&self.pool)
            .await?;
            if hit.is_some() {
                found.push(key.clone());
            }
        }
        Ok(found)
    }

    async fn mark_sent(
        &self,
        who: &Person,
        kind: NudgeKind,
        keys: &[String],
    ) -> Result<(), StoreError> {
        let mut transaction = self.pool.begin().await?;
        insert_sent_keys(&mut transaction, who, kind, keys).await?;
        transaction.commit().await?;
        Ok(())
    }

    async fn count_since(&self, who: &Person, since: DateTime<Utc>) -> Result<usize, StoreError> {
        let count: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM notifications WHERE tenant_id = ? AND user_id = ? \
             AND kind != 'reminder' AND created_at >= ?",
        )
        .bind(&who.tenant)
        .bind(&who.user)
        .bind(stamp(since))
        .fetch_one(&self.pool)
        .await?;
        Ok(usize::try_from(count).unwrap_or(0))
    }

    async fn recent(
        &self,
        who: &Person,
        kind: NudgeKind,
        limit: usize,
    ) -> Result<Vec<String>, StoreError> {
        let rows = sqlx::query(
            "SELECT nonce, sealed FROM notifications WHERE tenant_id = ? AND user_id = ? \
             AND kind = ? ORDER BY created_at DESC LIMIT ?",
        )
        .bind(&who.tenant)
        .bind(&who.user)
        .bind(kind.as_str())
        .bind(row_limit(limit))
        .fetch_all(&self.pool)
        .await?;
        let mut texts = Vec::new();
        for row in &rows {
            match self.seal.open(&Sealed::read(row)?) {
                Some(text) => texts.push(text),
                None => {
                    tracing::warn!(user = %who.user, "a sealed nudge does not open; left out of recent nudges");
                }
            }
        }
        Ok(texts)
    }

    // three writes in one transaction: the notification, the message in the home chat, and the
    // key that says "already said this". if we crash in between, either all of it happened or
    // none of it.
    async fn send(&self, who: &Person, nudge: &Nudge) -> Result<(), StoreError> {
        let sealed = self.seal.seal("the nudge", &nudge.text)?;
        let delivery = Delivery {
            tenant: &who.tenant,
            user: &who.user,
            kind: nudge.kind.as_str(),
            text: &nudge.text,
            sealed,
            at: Utc::now(),
        };
        let mut transaction = self.pool.begin().await?;
        home::deliver(&mut transaction, delivery).await?;
        insert_sent_keys(&mut transaction, who, nudge.kind, &nudge.keys).await?;
        transaction.commit().await?;
        Ok(())
    }

    async fn feedback(
        &self,
        who: &Person,
        id: &str,
        helpful: bool,
    ) -> Result<Option<NudgeKind>, StoreError> {
        let kind: Option<String> = sqlx::query_scalar(
            "UPDATE notifications SET helpful = ? WHERE id = ? AND tenant_id = ? AND user_id = ? \
             RETURNING kind",
        )
        .bind(i64::from(helpful))
        .bind(id)
        .bind(&who.tenant)
        .bind(&who.user)
        .fetch_optional(&self.pool)
        .await?;
        Ok(kind.as_deref().and_then(NudgeKind::parse))
    }

    async fn prune(&self, before: DateTime<Utc>) -> Result<u64, StoreError> {
        let done = sqlx::query("DELETE FROM nudges_sent WHERE created_at < ?")
            .bind(stamp(before))
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected())
    }
}
