//! The cross-origin policy: which websites may read our answers from a browser.

// browsers dont let one website read answers from another one, unless that one says its ok. this
// is us saying its ok. with cookies involved the rules are stricter: no "*" allowed, everything
// has to be named.

use axum::http::{HeaderValue, Method, header};
use tower_http::cors::{Any, CorsLayer};

/// The layer for these origins. A single * allows any; an empty list adds no CORS headers.
/// With credentials, the listed origins may send cookies and only the headers the page uses pass.
pub fn cors(origins: &[String], credentials: bool) -> Option<CorsLayer> {
    if origins.is_empty() {
        return None;
    }
    let layer = CorsLayer::new();
    if origins.iter().any(|origin| origin == "*") {
        return Some(
            layer
                .allow_origin(Any)
                .allow_methods(Any)
                .allow_headers(Any),
        );
    }
    let layer = layer.allow_origin(parse_origins(origins));
    if credentials {
        return Some(
            layer
                .allow_methods([Method::GET, Method::POST, Method::PUT])
                .allow_headers([header::CONTENT_TYPE])
                .allow_credentials(true),
        );
    }
    Some(layer.allow_methods(Any).allow_headers(Any))
}

/// The origins as header values. One that cannot be a header value is skipped and logged.
fn parse_origins(origins: &[String]) -> Vec<HeaderValue> {
    let mut parsed = Vec::with_capacity(origins.len());
    for origin in origins {
        match origin.parse() {
            Ok(value) => parsed.push(value),
            Err(error) => {
                tracing::warn!(%origin, %error, "cors origin is not a valid header value; skipped");
            }
        }
    }
    parsed
}
