//! The HTTP surface: one file or folder per group of routes, merged into one router here.

// every group has the same shape: a state with only what it needs, a routes(state) function that
// says which path goes where, and one small function per path.
// a handler reads top to bottom: who is calling, do we have what we need, do it, answer. every
// step can refuse with ?, and the refusal is just the response that goes back.
//
// gate      who may call
// failure   how we say no

pub mod admin;
pub mod canvas;
pub mod chat;
pub mod conversation;
mod cors;
pub mod failure;
pub mod gate;
pub mod health;
pub mod home;
pub mod memories;
pub mod notifications;
pub mod sandbox;
pub mod web;

use axum::Router;
use axum::extract::DefaultBodyLimit;
use tower::limit::ConcurrencyLimitLayer;
use tower_http::trace::TraceLayer;

pub use cors::cors;

/// The state each group of routes reads.
pub struct States {
    /// Chat, confirm and conversation routes.
    pub chat: chat::ChatState,
    /// Health routes.
    pub health: health::HealthState,
    /// Memory routes.
    pub memories: memories::MemoryState,
    /// Sandbox routes.
    pub sandbox: sandbox::SandboxState,
    /// Canvas feed link routes.
    pub canvas: canvas::CanvasState,
    /// Reminder and notification routes.
    pub notifications: notifications::NotificationState,
    /// Web sign-in routes. None while the web sign-in is off.
    pub web: Option<web::WebState>,
    /// Admin routes.
    pub admin: admin::AdminState,
}

/// Limits applied to the whole HTTP surface. Built from the http section; no Default.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    /// Largest request body accepted, in bytes.
    pub max_body_bytes: usize,
    /// Requests handled at once. Zero removes the limit.
    pub concurrency: usize,
}

/// Full application router.
pub fn router(states: States, limits: Limits, cors_origins: &[String]) -> Router {
    let has_sign_in = states.web.is_some();
    let mut router = Router::new()
        .merge(health::routes(states.health))
        .merge(admin::routes(states.admin))
        .merge(chat::routes(states.chat.clone()))
        .merge(conversation::routes(states.chat))
        .merge(memories::routes(states.memories))
        .merge(sandbox::routes(states.sandbox))
        .merge(canvas::routes(states.canvas))
        .merge(notifications::routes(states.notifications));
    if let Some(state) = states.web {
        router = router.merge(web::routes(state));
    }
    router = router
        .layer(DefaultBodyLimit::max(limits.max_body_bytes))
        .layer(TraceLayer::new_for_http());
    if let Some(layer) = cors(cors_origins, has_sign_in) {
        router = router.layer(layer);
    }
    if limits.concurrency > 0 {
        router = router.layer(ConcurrencyLimitLayer::new(limits.concurrency));
    }
    router
}
