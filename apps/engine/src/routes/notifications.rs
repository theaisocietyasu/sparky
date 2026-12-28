//! Reminders and notifications. The web lists, reads and cancels its own with the session; the bot
//! polls what is waiting with the service token, sends each as a direct message, and says so.

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use serde::Serialize;

use crate::core::traits::nudge::NudgeStore;
use crate::core::traits::reminder::ReminderStore;
use crate::core::types::nudge::{NudgeFeedback, NudgeKind, NudgePrefs, Person};
use crate::core::types::reminder::{NotificationList, OutgoingList, ReminderList, SentRequest};
use crate::core::types::store::StoreError;
use crate::routes::failure::{Handled, refuse};
use crate::routes::gate::{Caller, Gate};

/// The last hour of a day, as quiet time counts them.
const LAST_HOUR: u8 = 23;

/// What the reminder and notification routes read.
#[derive(Clone)]
pub struct NotificationState {
    /// Tells who is calling.
    pub gate: Gate,
    /// Where reminders are kept. None when reminders are off.
    pub reminders: Option<Arc<dyn ReminderStore>>,
    /// Where nudges are kept. None when nudges are off.
    pub nudges: Option<Arc<dyn NudgeStore>>,
    /// Quiet time for a student who set nothing.
    pub nudge_defaults: NudgePrefs,
    /// Tenant a web session acts in.
    pub default_tenant: String,
    /// Most notifications a list or one poll returns.
    pub list_limit: usize,
}

impl NotificationState {
    /// The signed-in student and the reminder store, or the response that refuses the call.
    fn web_caller(
        &self,
        headers: &HeaderMap,
    ) -> Result<(Person, Arc<dyn ReminderStore>), Response> {
        let Caller::Web(session) = self.gate.caller(headers)? else {
            return Err(refuse(StatusCode::FORBIDDEN, "web sessions only"));
        };
        let student = Person {
            tenant: self.default_tenant.clone(),
            user: session.user_id,
        };
        Ok((student, self.require_reminders()?))
    }

    /// The signed-in student and the nudge store, or the response that refuses the call.
    fn nudge_caller(&self, headers: &HeaderMap) -> Result<(Person, Arc<dyn NudgeStore>), Response> {
        let (student, _) = self.web_caller(headers)?;
        let store = self
            .nudges
            .clone()
            .ok_or_else(|| refuse(StatusCode::SERVICE_UNAVAILABLE, "nudges are not enabled"))?;
        Ok((student, store))
    }

    /// The reminder store, or the answer when reminders are off.
    fn require_reminders(&self) -> Result<Arc<dyn ReminderStore>, Response> {
        self.reminders
            .clone()
            .ok_or_else(|| refuse(StatusCode::SERVICE_UNAVAILABLE, "reminders are not enabled"))
    }

    /// What the student set about nudges, or the defaults.
    async fn prefs_of(
        &self,
        student: &Person,
        store: &dyn NudgeStore,
    ) -> Result<NudgePrefs, Response> {
        let kept = store
            .prefs(student)
            .await
            .map_err(|error| store_failed(&error, "read nudge settings"))?;
        Ok(kept.unwrap_or_else(|| self.nudge_defaults.clone()))
    }
}

/// The reminder and notification routes.
pub fn routes(state: NotificationState) -> Router {
    Router::new()
        .route("/web/notifications", get(list))
        .route("/web/notifications/read", post(read))
        .route("/web/notifications/{id}/feedback", post(feedback))
        .route("/web/nudges", get(nudge_prefs).put(set_nudge_prefs))
        .route("/web/reminders", get(reminders))
        .route("/web/reminders/{id}", delete(cancel))
        .route("/notifications/outgoing", get(outgoing))
        .route("/notifications/sent", post(sent))
        .with_state(state)
}

/// GET /web/notifications: the student's newest notifications and how many are unread.
async fn list(State(state): State<NotificationState>, headers: HeaderMap) -> Handled {
    let (student, store) = state.web_caller(&headers)?;
    let notifications = store
        .notifications(&student.tenant, &student.user, state.list_limit)
        .await
        .map_err(|error| store_failed(&error, "read notifications"))?;
    let unread = notifications
        .iter()
        .filter(|notification| !notification.read)
        .count();
    let list = NotificationList {
        notifications,
        unread,
    };
    Ok(Json(list).into_response())
}

/// POST /web/notifications/read: marks every notification of the student read.
async fn read(State(state): State<NotificationState>, headers: HeaderMap) -> Handled {
    let (student, store) = state.web_caller(&headers)?;
    store
        .mark_all_read(&student.tenant, &student.user)
        .await
        .map_err(|error| store_failed(&error, "mark notifications read"))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// GET /web/reminders: the student's reminders, soonest first.
async fn reminders(State(state): State<NotificationState>, headers: HeaderMap) -> Handled {
    let (student, store) = state.web_caller(&headers)?;
    let reminders = store
        .list(&student.tenant, &student.user)
        .await
        .map_err(|error| store_failed(&error, "read reminders"))?;
    Ok(Json(ReminderList { reminders }).into_response())
}

/// DELETE /web/reminders/{id}: cancels one reminder of the student.
async fn cancel(
    State(state): State<NotificationState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Handled {
    let (student, store) = state.web_caller(&headers)?;
    let was_there = store
        .cancel(&student.tenant, &student.user, &id)
        .await
        .map_err(|error| store_failed(&error, "cancel the reminder"))?;
    if !was_there {
        return Err(refuse(StatusCode::NOT_FOUND, "no such reminder"));
    }
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// GET /notifications/outgoing: notifications the bot has not sent yet. Service token only.
async fn outgoing(State(state): State<NotificationState>, headers: HeaderMap) -> Handled {
    state.gate.require_service(&headers)?;
    let notifications = state
        .require_reminders()?
        .outgoing(state.list_limit)
        .await
        .map_err(|error| store_failed(&error, "read outgoing notifications"))?;
    Ok(Json(OutgoingList { notifications }).into_response())
}

/// POST /notifications/sent: the bot delivered these. Service token only.
async fn sent(
    State(state): State<NotificationState>,
    headers: HeaderMap,
    Json(request): Json<SentRequest>,
) -> Handled {
    state.gate.require_service(&headers)?;
    state
        .require_reminders()?
        .mark_sent(&request.ids)
        .await
        .map_err(|error| store_failed(&error, "mark notifications sent"))?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// GET /web/nudges: the student's quiet time and the kinds they switched off.
async fn nudge_prefs(State(state): State<NotificationState>, headers: HeaderMap) -> Handled {
    let (student, store) = state.nudge_caller(&headers)?;
    let prefs = state.prefs_of(&student, store.as_ref()).await?;
    Ok(Json(prefs).into_response())
}

/// PUT /web/nudges: keeps the student's quiet time and the kinds they switched off.
async fn set_nudge_prefs(
    State(state): State<NotificationState>,
    headers: HeaderMap,
    Json(prefs): Json<NudgePrefs>,
) -> Handled {
    let (student, store) = state.nudge_caller(&headers)?;
    if prefs.quiet_start > LAST_HOUR || prefs.quiet_end > LAST_HOUR {
        return Err(refuse(
            StatusCode::UNPROCESSABLE_ENTITY,
            "hours are 0 to 23",
        ));
    }
    keep_prefs(store.as_ref(), &student, &prefs).await?;
    Ok(Json(prefs).into_response())
}

/// What the student turned off by saying a nudge was not useful.
#[derive(Debug, Serialize)]
struct FeedbackResult {
    /// The kind switched off, when a nudge was marked not useful.
    turned_off: Option<NudgeKind>,
}

// thumbs down on a nudge switches that whole kind off. no settings page, no "are you sure". if
// you didnt like it, you dont get it again.
/// POST /web/notifications/{id}/feedback: whether a nudge was useful. Not useful switches its kind off.
async fn feedback(
    State(state): State<NotificationState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(request): Json<NudgeFeedback>,
) -> Handled {
    let (student, store) = state.nudge_caller(&headers)?;
    let kind = store
        .feedback(&student, &id, request.helpful)
        .await
        .map_err(|error| store_failed(&error, "keep the feedback"))?;
    let turned_off = kind.filter(|_| !request.helpful);
    if let Some(kind) = turned_off {
        let mut prefs = state.prefs_of(&student, store.as_ref()).await?;
        if !prefs.off.contains(&kind) {
            prefs.off.push(kind);
        }
        keep_prefs(store.as_ref(), &student, &prefs).await?;
    }
    Ok(Json(FeedbackResult { turned_off }).into_response())
}

/// Writes what the student set about nudges.
async fn keep_prefs(
    store: &dyn NudgeStore,
    student: &Person,
    prefs: &NudgePrefs,
) -> Result<(), Response> {
    store
        .set_prefs(student, prefs)
        .await
        .map_err(|error| store_failed(&error, "keep nudge settings"))
}

/// The 500 for a store that failed, logged. action completes the sentence "could not ...".
fn store_failed(error: &StoreError, action: &str) -> Response {
    tracing::error!(%error, "could not {action}");
    refuse(
        StatusCode::INTERNAL_SERVER_ERROR,
        format!("could not {action}"),
    )
}
