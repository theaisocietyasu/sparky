//! What every tool that talks HTTP needs: a client, a capped body, and a short reason for a failure.

use std::time::Duration;

use reqwest::{RequestBuilder, Response};

use crate::core::types::tools::ToolError;

/// Why a body was not read to its end.
pub(crate) enum BodyError {
    /// It is larger than allowed.
    TooLarge,
    /// The connection broke.
    Read(reqwest::Error),
}

/// A client whose every request is bounded by timeout.
pub(crate) fn client(timeout: Duration) -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(timeout)
        .build()
        .map_err(|error| error.to_string())
}

/// Sends a request and reads the reply as text. The errors name the service we asked.
pub(crate) async fn fetch_text(
    request: RequestBuilder,
    service: &str,
) -> Result<String, ToolError> {
    let unreachable_error =
        |error| ToolError::Failed(format!("{service} unreachable: {}", failure(&error)));
    let response = request.send().await.map_err(unreachable_error)?;
    let status = response.status();
    if !status.is_success() {
        return Err(ToolError::Failed(format!(
            "{service} returned {}",
            status.as_u16()
        )));
    }
    response.text().await.map_err(unreachable_error)
}

// content_length is only what the other side says. so we also count while reading, or a 5 GB file
// that says its 1 MB fills the memory.
/// The body of a response, refused once it is larger than max_bytes.
pub(crate) async fn read_capped(
    mut response: Response,
    max_bytes: u64,
) -> Result<Vec<u8>, BodyError> {
    if response
        .content_length()
        .is_some_and(|length| length > max_bytes)
    {
        return Err(BodyError::TooLarge);
    }
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(BodyError::Read)? {
        if (body.len() + chunk.len()) as u64 > max_bytes {
            return Err(BodyError::TooLarge);
        }
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}

// the full reqwest error has the url in it, and a canvas feed url is basically a password. so
// only these three short reasons get out.
/// The kind of failure a request met, without the URL or body it carried.
pub(crate) fn failure(error: &reqwest::Error) -> &'static str {
    if error.is_timeout() {
        "timed out"
    } else if error.is_connect() {
        "could not connect"
    } else {
        "request failed"
    }
}
