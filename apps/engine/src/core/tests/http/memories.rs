//! The memory routes over the SQLite store: list, forget by number and all, token, rate limit.

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::http::{Method, StatusCode};
use chrono::{Offset, Utc};
use secrecy::SecretString;
use serde_json::{Value, json};

use crate::core::tests::support::{arizona, bearer, send};
use crate::core::traits::memory::MemoryStore;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::memory::{MemoryKind, NewMemory};
use crate::routes::gate::{Gate, RateLimiter};
use crate::routes::memories::{self, MemoryState};
use crate::stores::sqlite::{MemoryLimits, Seal, SqliteStore, StoreOptions};

const TOKEN: &str = "change-me";

async fn filled_store() -> Arc<dyn MemoryStore> {
    let options = StoreOptions {
        path: "sqlite::memory:".into(),
        max_connections: 1,
        busy_timeout: Duration::from_secs(1),
    };
    let Ok(store) = SqliteStore::open(&options).await else {
        unreachable!("an in-memory store opens")
    };
    let limits = MemoryLimits {
        max_per_user: 50,
        task_soon_days: 7,
        offset: Utc.fix(),
    };
    let memory: Arc<dyn MemoryStore> = Arc::new(store.memory(Seal::new(&[7; 32]), limits));
    for (user, text) in [("111", "first"), ("111", "second"), ("222", "theirs")] {
        let ctx = RequestContext::new("guild", user, Duration::from_secs(5));
        let new = NewMemory {
            kind: MemoryKind::Fact,
            text: text.into(),
            due: None,
            sensitive: false,
        };
        assert!(memory.remember(&ctx, &new).await.is_ok());
    }
    memory
}

fn router(store: Arc<dyn MemoryStore>, per_min: u32) -> Router {
    memories::routes(MemoryState {
        gate: Gate {
            service_token: SecretString::from(TOKEN),
            web: None,
        },
        rate_limit: RateLimiter::new(per_min),
        store,
        request_budget: Duration::from_secs(5),
        offset: arizona(),
        default_tenant: "guild".into(),
    })
}

async fn post(router: &Router, path: &str, token: &str, body: Value) -> (StatusCode, Value) {
    send(router.clone(), Method::POST, path, bearer(token), body).await
}

fn texts(list: &Value) -> Vec<String> {
    list["memories"].as_array().map_or_default(|a| {
        a.iter()
            .filter_map(|m| m["text"].as_str().map(str::to_owned))
            .collect()
    })
}

#[tokio::test]
async fn list_numbers_the_callers_memories_newest_first() {
    let router = router(filled_store().await, 60);
    let (status, list) = post(&router, "/memories/list", TOKEN, json!({"user_id": "111"})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(texts(&list), ["second", "first"]);
    assert_eq!(list["memories"][0]["number"], 1);
    assert_eq!(list["memories"][0]["kind"], "fact");
    assert_eq!(list["memories"][0]["id"].as_str().map(str::len), Some(8));
}

#[tokio::test]
async fn forget_by_number_then_all_touches_only_the_caller() {
    let store = filled_store().await;
    let router = router(store, 60);
    let body = json!({"user_id": "111", "number": 1});
    let (status, done) = post(&router, "/memories/forget", TOKEN, body).await;
    assert_eq!(
        (status, done["removed"].as_u64()),
        (StatusCode::OK, Some(1))
    );
    let (_, list) = post(&router, "/memories/list", TOKEN, json!({"user_id": "111"})).await;
    assert_eq!(texts(&list), ["first"]);
    let body = json!({"user_id": "111", "number": 9});
    let (status, _) = post(&router, "/memories/forget", TOKEN, body).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (_, done) = post(
        &router,
        "/memories/forget",
        TOKEN,
        json!({"user_id": "111"}),
    )
    .await;
    assert_eq!(done["removed"].as_u64(), Some(1));
    let (_, list) = post(&router, "/memories/list", TOKEN, json!({"user_id": "222"})).await;
    assert_eq!(texts(&list), ["theirs"]);
}

#[tokio::test]
async fn a_wrong_token_is_refused_and_the_rate_limit_applies() {
    let router = router(filled_store().await, 1);
    let (status, _) = post(
        &router,
        "/memories/list",
        "wrong",
        json!({"user_id": "111"}),
    )
    .await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = post(&router, "/memories/list", TOKEN, json!({"user_id": "111"})).await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = post(&router, "/memories/list", TOKEN, json!({"user_id": "111"})).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
}
