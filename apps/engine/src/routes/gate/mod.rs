//! The gate every route stands behind: the service bearer token, the web session, and the per-user rate limit.

// two kinds of callers. the discord bot has the service token and tells us who is talking, and we
// believe it. the browser has a cookie, and there we never believe what it says about who it is,
// only what we wrote in the cookie ourselves.

pub mod rate_limit;
pub mod session;

use axum::http::{HeaderMap, StatusCode, header};
use axum::response::Response;
use secrecy::{ExposeSecret, SecretString};

use crate::core::types::http::web::Session;
use crate::routes::failure::refuse;

pub use rate_limit::RateLimiter;
pub use session::WebAuth;

/// Who is calling: the bot with the service token, or a student with a web session.
pub enum Caller {
    /// The bot. The user and roles come from the request body.
    Service,
    /// A signed-in student. The user and roles come from the session, never the body.
    Web(Session),
}

/// What a route needs to tell who is calling.
#[derive(Clone)]
pub struct Gate {
    /// Bearer token the bot and the console call with.
    pub service_token: SecretString,
    /// Reads web sessions. None while the web sign-in is off.
    pub web: Option<WebAuth>,
}

impl Gate {
    /// The caller of a request, or the 401 that refuses it.
    pub fn caller(&self, headers: &HeaderMap) -> Result<Caller, Response> {
        if self.has_service_token(headers) {
            return Ok(Caller::Service);
        }
        if let Some(session) = self.session(headers) {
            return Ok(Caller::Web(session));
        }
        Err(refuse(
            StatusCode::UNAUTHORIZED,
            "missing or wrong bearer token or session",
        ))
    }

    /// Lets the service token through and nobody else.
    pub fn require_service(&self, headers: &HeaderMap) -> Result<(), Response> {
        if self.has_service_token(headers) {
            return Ok(());
        }
        Err(refuse(
            StatusCode::UNAUTHORIZED,
            "missing or wrong bearer token",
        ))
    }

    /// The session of a signed-in student, or the 401 that asks them to sign in.
    pub fn require_session(&self, headers: &HeaderMap) -> Result<Session, Response> {
        self.session(headers)
            .ok_or_else(|| refuse(StatusCode::UNAUTHORIZED, "sign in first"))
    }

    /// The web session of a request, when the sign-in is on and the cookie is good.
    fn session(&self, headers: &HeaderMap) -> Option<Session> {
        self.web.as_ref()?.session(headers)
    }

    /// Whether the headers carry the service bearer token.
    fn has_service_token(&self, headers: &HeaderMap) -> bool {
        headers
            .get(header::AUTHORIZATION)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.strip_prefix("Bearer "))
            .is_some_and(|presented| {
                let expected = self.service_token.expose_secret();
                is_same_secret(presented.as_bytes(), expected.as_bytes())
            })
    }
}

// why not just ==? because == stops at the first wrong letter. so a guess with a right start
// takes a tiny bit longer, and with enough tries you can measure your way through the token. this
// one always looks at all of it.
/// Whether two secrets are equal, in time that depends only on their lengths.
pub(crate) fn is_same_secret(presented: &[u8], expected: &[u8]) -> bool {
    if presented.len() != expected.len() {
        return false;
    }
    let mut difference = 0;
    for (left, right) in presented.iter().zip(expected) {
        difference |= left ^ right;
    }
    difference == 0
}
