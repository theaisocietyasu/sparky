//! Memories in the SQLite file. Sensitive text is sealed at rest.

use async_trait::async_trait;
use chrono::{DateTime, Duration, FixedOffset, NaiveDate, NaiveTime, TimeZone, Utc};
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqliteConnection, SqlitePool};
use uuid::Uuid;

use super::column::{read_optional_stamp, read_stamp, row_limit, stamp};
use super::seal::{Seal, Sealed};
use crate::core::traits::memory::MemoryStore;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::memory::{Memory, MemoryKind, NewMemory};
use crate::core::types::store::StoreError;

/// How many memories a student keeps, and what counts as due soon.
#[derive(Debug, Clone, Copy)]
pub struct MemoryLimits {
    /// Memories per student; at the cap the oldest fact goes first.
    pub max_per_user: usize,
    /// A task due within this many days is recalled first.
    pub task_soon_days: i64,
    /// The clock of the day a task is due on.
    pub offset: FixedOffset,
}

/// Memories held in the SQLite file.
pub struct SqliteMemory {
    pool: SqlitePool,
    seal: Seal,
    limits: MemoryLimits,
}

/// The last second of the day due, by the local clock.
fn end_of_day(due: NaiveDate, offset: FixedOffset) -> Option<DateTime<Utc>> {
    let end = due.and_time(NaiveTime::from_hms_opt(23, 59, 59)?);
    offset
        .from_local_datetime(&end)
        .single()
        .map(|time| time.with_timezone(&Utc))
}

impl SqliteMemory {
    /// Wraps a pool, the seal for sensitive rows, and the per-student limits.
    pub fn new(pool: SqlitePool, seal: Seal, limits: MemoryLimits) -> Self {
        Self { pool, seal, limits }
    }

    /// The memory a row holds, or None when a sealed row does not open.
    fn read_memory(&self, row: &SqliteRow) -> Result<Option<Memory>, StoreError> {
        let id: String = row.try_get("id")?;
        let kind: String = row.try_get("kind")?;
        // the key changed or the row is broken. lose this one memory, not the whole answer.
        let Some(content) = self.read_content(row)? else {
            tracing::warn!(memory_id = %id, "a sealed memory does not open; left out of recall");
            return Ok(None);
        };
        Ok(Some(Memory {
            id: Uuid::parse_str(&id).map_err(|error| StoreError::Database(error.to_string()))?,
            kind: MemoryKind::parse(&kind)
                .ok_or_else(|| StoreError::Database(format!("memory kind {kind} is unknown")))?,
            content,
            sensitive: row.try_get("sensitive")?,
            created_at: read_stamp(row, "created_at")?,
            expires_at: read_optional_stamp(row, "expires_at")?,
        }))
    }

    /// The text of a row in clear, or None when it is sealed and does not open.
    fn read_content(&self, row: &SqliteRow) -> Result<Option<String>, StoreError> {
        let bytes: Vec<u8> = row.try_get("content")?;
        let sensitive: bool = row.try_get("sensitive")?;
        if !sensitive {
            let text = String::from_utf8(bytes)
                .map_err(|error| StoreError::Database(error.to_string()))?;
            return Ok(Some(text));
        }
        let nonce: Option<Vec<u8>> = row.try_get("nonce")?;
        let Some(nonce) = nonce else {
            return Ok(None);
        };
        Ok(self.seal.open(&Sealed { nonce, bytes }))
    }

    /// When a memory stops being recalled: a task with a date at the end of that day, the rest never.
    fn expiry(&self, memory: &NewMemory) -> Result<Option<DateTime<Utc>>, StoreError> {
        let (MemoryKind::Task, Some(due)) = (memory.kind, memory.due) else {
            return Ok(None);
        };
        let end = end_of_day(due, self.limits.offset)
            .ok_or_else(|| StoreError::Database(format!("due date {due}")))?;
        Ok(Some(end))
    }

    /// Deletes the oldest memories of the caller until one more fits under the cap.
    async fn make_room(
        &self,
        connection: &mut SqliteConnection,
        ctx: &RequestContext,
    ) -> Result<(), StoreError> {
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM memories WHERE tenant_id = ? AND user_id = ?")
                .bind(&ctx.tenant_id)
                .bind(&ctx.user_id)
                .fetch_one(&mut *connection)
                .await?;
        let over = count + 1 - row_limit(self.limits.max_per_user);
        if over <= 0 {
            return Ok(());
        }
        // why facts first? a lost fact comes up again on its own, a lost deadline hurts.
        // so facts go first, then preferences, then tasks. oldest first within each.
        sqlx::query(
            "DELETE FROM memories WHERE id IN (SELECT id FROM memories \
             WHERE tenant_id = ? AND user_id = ? ORDER BY \
             CASE kind WHEN 'fact' THEN 0 WHEN 'preference' THEN 1 ELSE 2 END, created_at \
             LIMIT ?)",
        )
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(over)
        .execute(&mut *connection)
        .await?;
        Ok(())
    }

    /// Writes one memory of the caller, sealed when it is sensitive.
    async fn insert(
        &self,
        connection: &mut SqliteConnection,
        ctx: &RequestContext,
        memory: &Memory,
        source_seq: Option<i64>,
    ) -> Result<(), StoreError> {
        let (content, nonce) = if memory.sensitive {
            let sealed = self.seal.seal("a sensitive memory", &memory.content)?;
            (sealed.bytes, Some(sealed.nonce))
        } else {
            (memory.content.as_bytes().to_vec(), None)
        };
        sqlx::query(
            "INSERT INTO memories (id, tenant_id, user_id, kind, content, sensitive, nonce, \
             source_conversation, source_seq, created_at, expires_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(memory.id.to_string())
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(memory.kind.as_str())
        .bind(content)
        .bind(memory.sensitive)
        .bind(nonce)
        .bind(ctx.conversation_id.to_string())
        .bind(source_seq)
        .bind(stamp(memory.created_at))
        .bind(memory.expires_at.map(stamp))
        .execute(connection)
        .await?;
        Ok(())
    }
}

/// The newest message of the conversation a memory comes from, None when it has no message yet.
async fn newest_message(
    connection: &mut SqliteConnection,
    ctx: &RequestContext,
) -> Result<Option<i64>, StoreError> {
    let newest: Option<i64> =
        sqlx::query_scalar("SELECT MAX(seq) FROM messages WHERE conversation_id = ?")
            .bind(ctx.conversation_id.to_string())
            .fetch_one(connection)
            .await?;
    Ok(newest)
}

#[async_trait]
impl MemoryStore for SqliteMemory {
    async fn recall(&self, ctx: &RequestContext) -> Result<Vec<Memory>, StoreError> {
        let now = Utc::now();
        let soon = now + Duration::days(self.limits.task_soon_days);
        let rows = sqlx::query(
            "SELECT id, kind, content, sensitive, nonce, created_at, expires_at \
             FROM memories WHERE tenant_id = ? AND user_id = ? \
             AND (expires_at IS NULL OR expires_at > ?) \
             ORDER BY CASE WHEN kind = 'task' AND expires_at <= ? THEN 0 ELSE 1 END, \
             CASE WHEN kind = 'task' AND expires_at <= ? THEN expires_at END, \
             created_at DESC",
        )
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(stamp(now))
        .bind(stamp(soon))
        .bind(stamp(soon))
        .fetch_all(&self.pool)
        .await?;
        let mut memories = Vec::with_capacity(rows.len());
        for row in &rows {
            if let Some(memory) = self.read_memory(row)? {
                memories.push(memory);
            }
        }
        Ok(memories)
    }

    async fn remember(&self, ctx: &RequestContext, new: &NewMemory) -> Result<Memory, StoreError> {
        let memory = Memory {
            id: Uuid::new_v4(),
            kind: new.kind,
            content: new.text.clone(),
            sensitive: new.sensitive,
            created_at: Utc::now(),
            expires_at: self.expiry(new)?,
        };
        let mut transaction = self.pool.begin().await?;
        let source_seq = newest_message(&mut transaction, ctx).await?;
        self.make_room(&mut transaction, ctx).await?;
        self.insert(&mut transaction, ctx, &memory, source_seq)
            .await?;
        transaction.commit().await?;
        Ok(memory)
    }

    async fn forget(&self, ctx: &RequestContext, id: Uuid) -> Result<bool, StoreError> {
        let done =
            sqlx::query("DELETE FROM memories WHERE id = ? AND tenant_id = ? AND user_id = ?")
                .bind(id.to_string())
                .bind(&ctx.tenant_id)
                .bind(&ctx.user_id)
                .execute(&self.pool)
                .await?;
        Ok(done.rows_affected() == 1)
    }

    async fn forget_all(&self, ctx: &RequestContext) -> Result<u64, StoreError> {
        let done = sqlx::query("DELETE FROM memories WHERE tenant_id = ? AND user_id = ?")
            .bind(&ctx.tenant_id)
            .bind(&ctx.user_id)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected())
    }
}
