//! The reminder and notification routes: web sessions see their own, the bot polls with the token.

use std::sync::Arc;
use std::time::Duration;

use axum::http::{HeaderMap, Method, StatusCode};
use chrono::Utc;
use secrecy::SecretString;
use serde_json::{Value, json};

use super::web::{SITE, auth, browser, session};
use crate::core::tests::support::{bearer, send};
use crate::core::traits::reminder::ReminderStore;
use crate::core::types::reminder::{NewReminder, Repeat};
use crate::routes::gate::Gate;
use crate::routes::notifications::{self, NotificationState};
use crate::stores::sqlite::{ReminderLimits, Seal, SqliteStore, StoreOptions};

const TOKEN: &str = "change-me";

async fn reminders() -> Arc<dyn ReminderStore> {
    let options = StoreOptions {
        path: "sqlite::memory:".into(),
        max_connections: 1,
        busy_timeout: Duration::from_secs(1),
    };
    let limits = ReminderLimits {
        max_per_user: 10,
        keep_days: 30,
    };
    match SqliteStore::open(&options).await {
        Ok(store) => Arc::new(store.reminders(Seal::new(&[7; 32]), limits)),
        Err(error) => unreachable!("an in-memory store opens: {error}"),
    }
}

fn state(store: Option<Arc<dyn ReminderStore>>) -> NotificationState {
    NotificationState {
        gate: Gate {
            service_token: SecretString::from(TOKEN),
            web: Some(auth()),
        },
        reminders: store,
        nudges: None,
        nudge_defaults: crate::core::types::nudge::NudgePrefs {
            quiet_start: 22,
            quiet_end: 8,
            off: Vec::new(),
        },
        default_tenant: "g".into(),
        list_limit: 10,
    }
}

fn student(user: &str) -> HeaderMap {
    let Some(sealed) = auth().seal(&session(user, &[], 3600)) else {
        unreachable!("the session seals")
    };
    browser(SITE, &sealed)
}

fn bot() -> HeaderMap {
    bearer(TOKEN)
}

async fn get(state: &NotificationState, path: &str, headers: HeaderMap) -> (StatusCode, Value) {
    call(state, Method::GET, path, headers, Value::Null).await
}

async fn call(
    state: &NotificationState,
    method: Method,
    path: &str,
    headers: HeaderMap,
    body: Value,
) -> (StatusCode, Value) {
    let router = notifications::routes(state.clone());
    send(router, method, path, headers, body).await
}

async fn fired(store: &Arc<dyn ReminderStore>, user: &str, text: &str) {
    let due = NewReminder {
        text: text.into(),
        due_at: Utc::now() + chrono::Duration::minutes(1),
        repeat: Repeat::Once,
    };
    let _ = store.add("g", user, &due).await;
    let _ = store.fire(Utc::now() + chrono::Duration::minutes(2)).await;
}

#[tokio::test]
async fn a_student_sees_and_reads_only_their_own_notifications() {
    let store = reminders().await;
    fired(&store, "111", "Essay due").await;
    fired(&store, "222", "Not yours").await;
    let state = state(Some(Arc::clone(&store)));
    let (status, list) = get(&state, "/web/notifications", student("111")).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(list["unread"], 1);
    assert_eq!(list["notifications"][0]["text"], "Essay due");
    let path = "/web/notifications/read";
    let (read, _) = call(&state, Method::POST, path, student("111"), Value::Null).await;
    assert_eq!(read, StatusCode::NO_CONTENT);
    let (_, list) = get(&state, "/web/notifications", student("111")).await;
    assert_eq!(list["unread"], 0);
}

#[tokio::test]
async fn a_student_lists_and_cancels_a_reminder() {
    let store = reminders().await;
    let due = NewReminder {
        text: "Lab report".into(),
        due_at: Utc::now() + chrono::Duration::hours(3),
        repeat: Repeat::Weekly,
    };
    let Ok(Some(kept)) = store.add("g", "111", &due).await else {
        unreachable!("kept")
    };
    let state = state(Some(Arc::clone(&store)));
    let (_, list) = get(&state, "/web/reminders", student("111")).await;
    assert_eq!(list["reminders"][0]["repeat"], "weekly");
    let path = format!("/web/reminders/{}", kept.id);
    let (other, _) = call(&state, Method::DELETE, &path, student("222"), Value::Null).await;
    assert_eq!(other, StatusCode::NOT_FOUND);
    let (mine, _) = call(&state, Method::DELETE, &path, student("111"), Value::Null).await;
    assert_eq!(mine, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn the_bot_polls_with_the_token_and_marks_what_it_sent() {
    let store = reminders().await;
    fired(&store, "111", "Gym").await;
    let state = state(Some(Arc::clone(&store)));
    let (refused, _) = get(&state, "/notifications/outgoing", student("111")).await;
    assert_eq!(refused, StatusCode::UNAUTHORIZED);
    let (status, out) = get(&state, "/notifications/outgoing", bot()).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(out["notifications"][0]["user_id"], "111");
    let id = out["notifications"][0]["id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let sent = json!({ "ids": [id] });
    let (done, _) = call(&state, Method::POST, "/notifications/sent", bot(), sent).await;
    assert_eq!(done, StatusCode::NO_CONTENT);
    let (_, out) = get(&state, "/notifications/outgoing", bot()).await;
    assert_eq!(out["notifications"].as_array().map(Vec::len), Some(0));
}

#[tokio::test]
async fn the_web_routes_refuse_the_bot_and_everything_is_off_without_a_store() {
    let on = state(Some(reminders().await));
    let (as_bot, _) = get(&on, "/web/notifications", bot()).await;
    assert_eq!(as_bot, StatusCode::FORBIDDEN);
    let (off, _) = get(&state(None), "/web/notifications", student("111")).await;
    assert_eq!(off, StatusCode::SERVICE_UNAVAILABLE);
}

#[tokio::test]
async fn not_useful_on_a_nudge_switches_its_kind_off() {
    use crate::core::traits::nudge::NudgeStore;
    use crate::core::types::nudge::{Nudge, NudgeKind, Person};
    let options = StoreOptions {
        path: "sqlite::memory:".into(),
        max_connections: 1,
        busy_timeout: Duration::from_secs(1),
    };
    let Ok(file) = SqliteStore::open(&options).await else {
        unreachable!("an in-memory store opens")
    };
    let nudges: Arc<dyn NudgeStore> = Arc::new(file.nudges(Seal::new(&[7; 32])));
    let reminders: Arc<dyn ReminderStore> = Arc::new(file.reminders(
        Seal::new(&[7; 32]),
        ReminderLimits {
            max_per_user: 5,
            keep_days: 30,
        },
    ));
    let who = Person {
        tenant: "g".into(),
        user: "111".into(),
    };
    let event = Nudge {
        kind: NudgeKind::Event,
        keys: vec!["event:1".into()],
        text: "Hackathon Friday".into(),
    };
    let _ = nudges.send(&who, &event).await;
    let mut state = state(Some(reminders));
    state.nudges = Some(Arc::clone(&nudges));
    let (_, list) = get(&state, "/web/notifications", student("111")).await;
    assert_eq!(list["notifications"][0]["kind"], "event");
    let Some(id) = list["notifications"][0]["id"].as_str().map(str::to_owned) else {
        unreachable!("an id")
    };
    let path = format!("/web/notifications/{id}/feedback");
    let not_useful = json!({"helpful": false});
    let (status, turned) = call(&state, Method::POST, &path, student("111"), not_useful).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(turned["turned_off"], "event");
    let (_, prefs) = get(&state, "/web/nudges", student("111")).await;
    assert_eq!(prefs["off"][0], "event");
    let bad = json!({"quiet_start": 30, "quiet_end": 8, "off": []});
    let (refused, _) = call(&state, Method::PUT, "/web/nudges", student("111"), bad).await;
    assert_eq!(refused, StatusCode::UNPROCESSABLE_ENTITY);
}
