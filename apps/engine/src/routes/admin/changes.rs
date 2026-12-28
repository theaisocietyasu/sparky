//! The changes a moderator makes: tools on or off, the instructions, the history, and the undo.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::Value;

use super::{AdminState, store_failed};
use crate::core::traits::admin::AdminStore;
use crate::core::types::admin::{
    AdminChange, ChangeKind, INSTRUCTIONS_KEY, InstructionsState, InstructionsUpdate, NewChange,
    ToolState, ToolSwitch,
};
use crate::core::types::store::StoreError;
use crate::routes::failure::{Handled, refuse};
use crate::runtime::harness::agent::Agent;

/// Applies every change in force in tenant, at boot. Returns how many there were.
pub async fn restore(
    store: &dyn AdminStore,
    tenant: &str,
    agent: &Agent,
) -> Result<usize, StoreError> {
    let current = store.current(tenant).await?;
    for change in &current {
        apply(agent, change);
    }
    Ok(current.len())
}

/// GET /admin/tools: every registered tool and whether it is offered.
pub(super) async fn tools(State(state): State<AdminState>, headers: HeaderMap) -> Handled {
    state.require_moderator(&headers)?;
    let set = state.agent.tools();
    let mut listed = Vec::new();
    for tool in set.all() {
        let definition = tool.definition();
        listed.push(ToolState {
            on: set.is_on(&definition.name),
            name: definition.name,
            description: definition.description,
            private: definition.private,
        });
    }
    Ok(Json(listed).into_response())
}

/// POST /admin/tools/{name}: offers the tool, or stops offering it, from the next turn.
pub(super) async fn switch_tool(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(name): Path<String>,
    Json(request): Json<ToolSwitch>,
) -> Handled {
    let actor = state.require_moderator(&headers)?;
    let is_registered = state
        .agent
        .tools()
        .all()
        .any(|tool| tool.definition().name == name);
    if !is_registered {
        return Err(refuse(StatusCode::NOT_FOUND, "no tool by that name"));
    }
    commit(
        &state,
        ChangeKind::Tool,
        name,
        Value::Bool(request.on),
        actor,
    )
    .await
}

/// GET /admin/instructions: the instructions in force and the configured ones.
pub(super) async fn instructions(State(state): State<AdminState>, headers: HeaderMap) -> Handled {
    state.require_moderator(&headers)?;
    let text = state.agent.instructions();
    let default_text = state.agent.default_instructions();
    let shown = InstructionsState {
        changed: text != default_text,
        text: text.to_string(),
        default_text: default_text.to_string(),
        max_chars: state.max_instructions_chars,
    };
    Ok(Json(shown).into_response())
}

/// PUT /admin/instructions: replaces the instructions, or returns to the configured ones with null.
pub(super) async fn set_instructions(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Json(request): Json<InstructionsUpdate>,
) -> Handled {
    let actor = state.require_moderator(&headers)?;
    let value = match request.text {
        None => Value::Null,
        Some(text) => {
            validate_instructions(&text, state.max_instructions_chars)?;
            Value::String(text)
        }
    };
    let key = INSTRUCTIONS_KEY.to_owned();
    commit(&state, ChangeKind::Instructions, key, value, actor).await
}

/// GET /admin/history: the latest changes, newest first.
pub(super) async fn history(State(state): State<AdminState>, headers: HeaderMap) -> Handled {
    state.require_moderator(&headers)?;
    let changes = state
        .require_store()?
        .history(&state.tenant, state.history_limit)
        .await
        .map_err(|error| store_failed(&error))?;
    Ok(Json(changes).into_response())
}

// undo doesnt delete anything. it takes the old value and saves it as a new change, so you can
// also undo the undo.
/// POST /admin/rollback/{id}: records the value of an earlier change again and applies it.
pub(super) async fn rollback(
    State(state): State<AdminState>,
    headers: HeaderMap,
    Path(id): Path<i64>,
) -> Handled {
    let actor = state.require_moderator(&headers)?;
    let earlier = state
        .require_store()?
        .change(&state.tenant, id)
        .await
        .map_err(|error| store_failed(&error))?
        .ok_or_else(|| refuse(StatusCode::NOT_FOUND, "no change by that id"))?;
    commit(&state, earlier.kind, earlier.key, earlier.value, actor).await
}

/// Refuses instructions that are empty or too long.
fn validate_instructions(text: &str, max_chars: usize) -> Result<(), Response> {
    if text.trim().is_empty() {
        return Err(refuse(
            StatusCode::BAD_REQUEST,
            "the instructions are empty",
        ));
    }
    if text.chars().count() > max_chars {
        return Err(refuse(
            StatusCode::PAYLOAD_TOO_LARGE,
            format!("the instructions are over {max_chars} characters"),
        ));
    }
    Ok(())
}

/// Records a change, applies it, and answers with it.
async fn commit(
    state: &AdminState,
    kind: ChangeKind,
    key: String,
    value: Value,
    actor: String,
) -> Handled {
    let new = NewChange {
        tenant_id: state.tenant.clone(),
        kind,
        key,
        value,
        actor,
    };
    let change = state
        .require_store()?
        .record(new)
        .await
        .map_err(|error| store_failed(&error))?;
    apply(&state.agent, &change);
    tracing::info!(id = change.id, kind = kind.as_str(), key = %change.key, actor = %change.actor, "admin change");
    Ok(Json(change).into_response())
}

/// Applies one recorded change to the running agent.
fn apply(agent: &Agent, change: &AdminChange) {
    match change.kind {
        ChangeKind::Tool => {
            let Some(on) = change.value.as_bool() else {
                return;
            };
            if !agent.tools().switch(&change.key, on) {
                tracing::warn!(tool = %change.key, "an admin change names a tool this engine does not have");
            }
        }
        ChangeKind::Instructions => {
            agent.set_instructions(change.value.as_str().map(str::to_owned));
        }
    }
}
