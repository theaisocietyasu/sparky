//! Canvas calendar feed links in the SQLite file, sealed at rest.

use async_trait::async_trait;
use chrono::Utc;
use secrecy::SecretString;
use sqlx::SqlitePool;

use super::Seal;
use super::column::stamp;
use super::seal::Sealed;
use crate::core::traits::tools::canvas::CanvasFeeds;
use crate::core::types::store::StoreError;

/// Feed links held in the SQLite file, one per student.
pub struct SqliteCanvasFeeds {
    pool: SqlitePool,
    seal: Seal,
}

impl SqliteCanvasFeeds {
    /// Wraps a pool and the seal the links are kept under.
    pub fn new(pool: SqlitePool, seal: Seal) -> Self {
        Self { pool, seal }
    }
}

#[async_trait]
impl CanvasFeeds for SqliteCanvasFeeds {
    async fn save(&self, user: &str, link: &str) -> Result<(), StoreError> {
        let sealed = self.seal.seal("the feed link", link)?;
        sqlx::query(
            "INSERT INTO canvas_feeds (user_id, nonce, sealed, created_at) VALUES (?, ?, ?, ?) \
             ON CONFLICT (user_id) DO UPDATE SET nonce = excluded.nonce, \
             sealed = excluded.sealed, created_at = excluded.created_at",
        )
        .bind(user)
        .bind(sealed.nonce)
        .bind(sealed.bytes)
        .bind(stamp(Utc::now()))
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    async fn load(&self, user: &str) -> Result<Option<SecretString>, StoreError> {
        let row = sqlx::query("SELECT nonce, sealed FROM canvas_feeds WHERE user_id = ?")
            .bind(user)
            .fetch_optional(&self.pool)
            .await?;
        let Some(row) = row else {
            return Ok(None);
        };
        let Some(link) = self.seal.open(&Sealed::read(&row)?) else {
            tracing::warn!(
                user,
                "a sealed Canvas feed link does not open; treated as not linked"
            );
            return Ok(None);
        };
        Ok(Some(SecretString::from(link)))
    }

    async fn delete(&self, user: &str) -> Result<bool, StoreError> {
        let done = sqlx::query("DELETE FROM canvas_feeds WHERE user_id = ?")
            .bind(user)
            .execute(&self.pool)
            .await?;
        Ok(done.rows_affected() > 0)
    }
}
