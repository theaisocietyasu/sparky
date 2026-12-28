//! Sends one request to a router and reads what comes back.

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use axum::response::IntoResponse;
use serde_json::Value;
use tower::ServiceExt as _;

/// Headers of a caller that presents this bearer token.
pub fn bearer(token: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let Ok(value) = format!("Bearer {token}").parse() else {
        unreachable!("a header value")
    };
    headers.insert(header::AUTHORIZATION, value);
    headers
}

/// Sends one request with a JSON body, null for none. Returns the status and the body read as JSON.
pub async fn send(
    router: Router,
    method: Method,
    path: &str,
    headers: HeaderMap,
    body: Value,
) -> (StatusCode, Value) {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header(header::CONTENT_TYPE, "application/json");
    for (name, value) in &headers {
        request = request.header(name, value);
    }
    let Ok(request) = request.body(Body::from(body.to_string())) else {
        unreachable!("the request builds")
    };
    match router.oneshot(request).await {
        Ok(response) => read_body(response).await,
        Err(error) => match error {},
    }
}

/// The status and the body of a response. A body that is not JSON reads as null.
pub async fn read_body(response: impl IntoResponse) -> (StatusCode, Value) {
    let response = response.into_response();
    let status = response.status();
    let Ok(bytes) = to_bytes(response.into_body(), usize::MAX).await else {
        unreachable!("a readable body")
    };
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, body)
}
