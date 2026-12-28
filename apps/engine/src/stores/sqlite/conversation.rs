//! Conversations and their messages in the SQLite file.

use async_trait::async_trait;
use chrono::Utc;
use sqlx::sqlite::SqliteRow;
use sqlx::{Row, SqlitePool};
use uuid::Uuid;

use super::column::{column_error, row_limit, stamp};
use crate::core::traits::conversation::ConversationStore;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::message::{Message, Role};
use crate::core::types::conversation::{
    ChatHit, ConversationSummary, Parent, StoredMessage, home_id,
};
use crate::core::types::store::StoreError;

/// The row role of a summary.
const SUMMARY: &str = "summary";

/// Most words of a search that are looked for.
const MAX_SEARCH_WORDS: usize = 12;

/// The role column of a message. The whole message, its own role included, is the content.
fn row_role(message: &Message) -> &'static str {
    match message.role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
        Role::Summary => SUMMARY,
    }
}

/// A message as the content column holds it.
fn to_content(message: &Message) -> Result<String, StoreError> {
    serde_json::to_string(message).map_err(|error| StoreError::Database(error.to_string()))
}

/// The message in a content column.
fn from_content(text: &str) -> Result<Message, StoreError> {
    serde_json::from_str(text).map_err(|error| column_error("message", error))
}

/// The message of a row, kept at position.
fn read_message(row: &SqliteRow, position: i64) -> Result<StoredMessage, StoreError> {
    let text: String = row.try_get("content")?;
    Ok(StoredMessage {
        position,
        message: from_content(&text)?,
    })
}

/// The message a conversation is a thread of, None when it is not a thread.
fn read_parent(row: &SqliteRow) -> Result<Option<Parent>, StoreError> {
    let id: Option<String> = row.try_get("parent_id")?;
    let position: Option<i64> = row.try_get("parent_seq")?;
    let (Some(id), Some(position)) = (id, position) else {
        return Ok(None);
    };
    let Ok(conversation_id) = Uuid::parse_str(&id) else {
        return Ok(None);
    };
    Ok(Some(Parent {
        conversation_id,
        position,
    }))
}

// the search syntax has its own operators, so a normal "-" or a quote from a student is a syntax
// error. we put every word in quotes, and the * makes "intern" also find "internship".
/// An FTS5 match over the words of query, each quoted and prefix matched, any of them.
fn fts_query(query: &str) -> Option<String> {
    let words: Vec<String> = query
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| word.chars().count() > 1)
        .take(MAX_SEARCH_WORDS)
        .map(|word| format!("\"{}\"*", word.to_lowercase()))
        .collect();
    (!words.is_empty()).then(|| words.join(" OR "))
}

/// One row to add to a conversation.
struct NewRow {
    role: &'static str,
    content: String,
    /// The last message a summary stands for, None on a normal message.
    covers: Option<i64>,
}

/// Conversations held in the SQLite file.
pub struct SqliteConversations {
    pool: SqlitePool,
}

impl SqliteConversations {
    /// Wraps a pool.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }

    /// Writes rows to the request conversation in one transaction, or NotOwned.
    async fn write(&self, ctx: &RequestContext, rows: &[NewRow]) -> Result<(), StoreError> {
        let now = stamp(Utc::now());
        let mut transaction = self.pool.begin().await?;
        // the ownership check is inside the update itself. zero rows touched means its not your
        // conversation, and nothing gets written.
        let touched = sqlx::query(
            "UPDATE conversations SET updated_at = ? WHERE id = ? AND tenant_id = ? AND user_id = ?",
        )
        .bind(&now)
        .bind(ctx.conversation_id.to_string())
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .execute(&mut *transaction)
        .await?;
        if touched.rows_affected() == 0 {
            return Err(StoreError::NotOwned);
        }
        for row in rows {
            sqlx::query(
                "INSERT INTO messages (conversation_id, role, content, covers, created_at) \
                 VALUES (?, ?, ?, ?, ?)",
            )
            .bind(ctx.conversation_id.to_string())
            .bind(row.role)
            .bind(&row.content)
            .bind(row.covers)
            .bind(&now)
            .execute(&mut *transaction)
            .await?;
        }
        transaction.commit().await?;
        Ok(())
    }

    /// Whether the request conversation belongs to the caller, at any visibility.
    async fn owned(&self, ctx: &RequestContext) -> Result<bool, StoreError> {
        let found = sqlx::query(
            "SELECT 1 FROM conversations WHERE id = ? AND tenant_id = ? AND user_id = ?",
        )
        .bind(ctx.conversation_id.to_string())
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .fetch_optional(&self.pool)
        .await?;
        Ok(found.is_some())
    }

    /// The latest summary of a conversation, at the position it covers. None on a short chat.
    async fn latest_summary(
        &self,
        conversation_id: &str,
    ) -> Result<Option<StoredMessage>, StoreError> {
        let row = sqlx::query(
            "SELECT seq, content, covers FROM messages WHERE conversation_id = ? AND role = ? \
             ORDER BY seq DESC LIMIT 1",
        )
        .bind(conversation_id)
        .bind(SUMMARY)
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let seq: i64 = row.try_get("seq")?;
        let covers: Option<i64> = row.try_get("covers")?;
        read_message(&row, covers.unwrap_or(seq)).map(Some)
    }

    /// The newest messages past position, oldest first, summaries left out.
    async fn messages_after(
        &self,
        conversation_id: &str,
        position: i64,
        limit: usize,
    ) -> Result<Vec<StoredMessage>, StoreError> {
        let newest_first = sqlx::query(
            "SELECT seq, content FROM messages WHERE conversation_id = ? AND role != ? AND seq > ? \
             ORDER BY seq DESC LIMIT ?",
        )
        .bind(conversation_id)
        .bind(SUMMARY)
        .bind(position)
        .bind(row_limit(limit.max(1)))
        .fetch_all(&self.pool)
        .await?;
        let mut messages = Vec::with_capacity(newest_first.len());
        for row in newest_first.iter().rev() {
            messages.push(read_message(row, row.try_get("seq")?)?);
        }
        Ok(messages)
    }
}

#[async_trait]
impl ConversationStore for SqliteConversations {
    async fn ensure(&self, ctx: &RequestContext, channel_id: &str) -> Result<(), StoreError> {
        let now = stamp(Utc::now());
        sqlx::query(
            "INSERT INTO conversations \
             (id, tenant_id, user_id, channel_id, visibility, created_at, updated_at) \
             VALUES (?, ?, ?, ?, ?, ?, ?) ON CONFLICT (id) DO NOTHING",
        )
        .bind(ctx.conversation_id.to_string())
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(channel_id)
        .bind(ctx.visibility.as_str())
        .bind(&now)
        .bind(&now)
        .execute(&self.pool)
        .await?;
        let same = sqlx::query(
            "SELECT 1 FROM conversations WHERE id = ? AND tenant_id = ? AND user_id = ? \
             AND channel_id = ? AND visibility = ?",
        )
        .bind(ctx.conversation_id.to_string())
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(channel_id)
        .bind(ctx.visibility.as_str())
        .fetch_optional(&self.pool)
        .await?;
        match same {
            Some(_) => Ok(()),
            None => Err(StoreError::NotOwned),
        }
    }

    async fn owns(&self, ctx: &RequestContext) -> Result<bool, StoreError> {
        let found = sqlx::query(
            "SELECT 1 FROM conversations WHERE id = ? AND tenant_id = ? AND user_id = ? \
             AND visibility = ?",
        )
        .bind(ctx.conversation_id.to_string())
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(ctx.visibility.as_str())
        .fetch_optional(&self.pool)
        .await?;
        Ok(found.is_some())
    }

    // long chats get summarized. a summary knows up to which message it covers, so loading =
    // latest summary + everything that came after. the old messages are never deleted, we just
    // dont read them again.
    async fn load(
        &self,
        ctx: &RequestContext,
        limit: usize,
    ) -> Result<Vec<StoredMessage>, StoreError> {
        if !self.owned(ctx).await? {
            return Ok(Vec::new());
        }
        let id = ctx.conversation_id.to_string();
        let summary = self.latest_summary(&id).await?;
        let covered = summary.as_ref().map_or(0, |summary| summary.position);
        let mut messages = Vec::new();
        messages.extend(summary);
        messages.extend(self.messages_after(&id, covered, limit).await?);
        Ok(messages)
    }

    async fn append(&self, ctx: &RequestContext, turns: &[Message]) -> Result<(), StoreError> {
        if turns.is_empty() {
            return Ok(());
        }
        let mut rows = Vec::with_capacity(turns.len());
        for message in turns {
            rows.push(NewRow {
                role: row_role(message),
                content: to_content(message)?,
                covers: None,
            });
        }
        self.write(ctx, &rows).await
    }

    async fn append_summary(
        &self,
        ctx: &RequestContext,
        summary: &Message,
        covers: i64,
    ) -> Result<(), StoreError> {
        if covers < 1 {
            return Err(StoreError::Database(
                "covers must be a message position".into(),
            ));
        }
        let row = NewRow {
            role: SUMMARY,
            content: to_content(summary)?,
            covers: Some(covers),
        };
        self.write(ctx, &[row]).await
    }

    async fn latest(
        &self,
        ctx: &RequestContext,
        channel_id: &str,
    ) -> Result<Option<Uuid>, StoreError> {
        let row = sqlx::query(
            "SELECT id FROM conversations WHERE tenant_id = ? AND user_id = ? AND channel_id = ? \
             AND visibility = ? AND ended_at IS NULL ORDER BY updated_at DESC LIMIT 1",
        )
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(channel_id)
        .bind(ctx.visibility.as_str())
        .fetch_optional(&self.pool)
        .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let id: String = row.try_get("id")?;
        Uuid::parse_str(&id)
            .map(Some)
            .map_err(|error| column_error(&format!("conversation id {id}"), error))
    }

    async fn end(&self, ctx: &RequestContext, channel_id: &str) -> Result<u64, StoreError> {
        let ended = sqlx::query(
            "UPDATE conversations SET ended_at = ? WHERE tenant_id = ? AND user_id = ? \
             AND channel_id = ? AND ended_at IS NULL AND id != ?",
        )
        .bind(stamp(Utc::now()))
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(channel_id)
        .bind(home_id(&ctx.tenant_id, &ctx.user_id).to_string())
        .execute(&self.pool)
        .await?;
        Ok(ended.rows_affected())
    }

    async fn list(
        &self,
        ctx: &RequestContext,
        channel_id: &str,
        limit: usize,
    ) -> Result<Vec<ConversationSummary>, StoreError> {
        let rows = sqlx::query(
            "SELECT c.id, c.updated_at, c.parent_id, c.parent_seq, (SELECT m.content FROM messages m \
             WHERE m.conversation_id = c.id AND m.role = 'user' ORDER BY m.seq LIMIT 1) AS first \
             FROM conversations c WHERE c.tenant_id = ? AND c.user_id = ? AND c.channel_id = ? \
             AND c.ended_at IS NULL AND c.id != ? ORDER BY c.updated_at DESC LIMIT ?",
        )
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(channel_id)
        .bind(home_id(&ctx.tenant_id, &ctx.user_id).to_string())
        .bind(row_limit(limit.max(1)))
        .fetch_all(&self.pool)
        .await?;
        let mut summaries = Vec::new();
        for row in &rows {
            let first: Option<String> = row.try_get("first")?;
            // a conversation without a question has no title, so there is nothing to show.
            let Some(first) = first else {
                continue;
            };
            summaries.push(ConversationSummary {
                id: row.try_get("id")?,
                title: from_content(&first)?.content,
                updated_at: row.try_get("updated_at")?,
                parent: read_parent(row)?,
            });
        }
        Ok(summaries)
    }

    async fn search(
        &self,
        ctx: &RequestContext,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ChatHit>, StoreError> {
        let Some(matched) = fts_query(query) else {
            return Ok(Vec::new());
        };
        let rows = sqlx::query(
            "SELECT c.id, c.channel_id, m.role, m.created_at, \
             snippet(messages_fts, 0, '', '', ' ... ', 24) AS snippet \
             FROM messages_fts JOIN messages m ON m.seq = messages_fts.rowid \
             JOIN conversations c ON c.id = m.conversation_id \
             WHERE messages_fts MATCH ? AND c.tenant_id = ? AND c.user_id = ? \
             AND c.visibility = 'private' AND c.id != ? \
             ORDER BY bm25(messages_fts) LIMIT ?",
        )
        .bind(matched)
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(ctx.conversation_id.to_string())
        .bind(row_limit(limit.max(1)))
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|row| {
                Ok(ChatHit {
                    conversation_id: row.try_get("id")?,
                    channel_id: row.try_get("channel_id")?,
                    role: row.try_get("role")?,
                    snippet: row.try_get("snippet")?,
                    at: row.try_get("created_at")?,
                })
            })
            .collect()
    }

    async fn link(&self, ctx: &RequestContext, parent: &Parent) -> Result<(), StoreError> {
        sqlx::query(
            "UPDATE conversations SET parent_id = ?, parent_seq = ? \
             WHERE id = ? AND tenant_id = ? AND user_id = ? AND parent_id IS NULL AND id != ? \
             AND EXISTS (SELECT 1 FROM messages m JOIN conversations p ON p.id = m.conversation_id \
             WHERE p.id = ? AND p.tenant_id = ? AND p.user_id = ? AND m.seq = ?)",
        )
        .bind(parent.conversation_id.to_string())
        .bind(parent.position)
        .bind(ctx.conversation_id.to_string())
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(parent.conversation_id.to_string())
        .bind(parent.conversation_id.to_string())
        .bind(&ctx.tenant_id)
        .bind(&ctx.user_id)
        .bind(parent.position)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn delete(&self, ctx: &RequestContext) -> Result<bool, StoreError> {
        if !self.owned(ctx).await? {
            return Ok(false);
        }
        let id = ctx.conversation_id.to_string();
        let mut transaction = self.pool.begin().await?;
        sqlx::query("DELETE FROM messages WHERE conversation_id = ?")
            .bind(&id)
            .execute(&mut *transaction)
            .await?;
        let gone =
            sqlx::query("DELETE FROM conversations WHERE id = ? AND tenant_id = ? AND user_id = ?")
                .bind(&id)
                .bind(&ctx.tenant_id)
                .bind(&ctx.user_id)
                .execute(&mut *transaction)
                .await?;
        transaction.commit().await?;
        Ok(gone.rows_affected() > 0)
    }
}
