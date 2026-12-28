//! What a llama-server reports about itself: the context one slot holds.

// why ask the server how much context it has when we could write it in the config? because then
// there are two numbers that can disagree. a 32k server with 4 slots gives each chat 8k, and
// thats the kind of thing you only find out when long chats start failing. so we ask at boot.

use std::time::Duration;

use secrecy::{ExposeSecret, SecretString};

/// How long the engine waits for the server to answer.
const TIMEOUT: Duration = Duration::from_secs(5);

/// The tokens one slot of the llama-server at base_url holds, prompt and completion together.
pub async fn slot_context(base_url: &str, api_key: &SecretString) -> Result<u32, String> {
    let root = base_url.trim_end_matches('/').trim_end_matches("/v1");
    let client = reqwest::Client::builder()
        .timeout(TIMEOUT)
        .build()
        .map_err(|error| format!("building the HTTP client: {error}"))?;
    let url = format!("{root}/props");
    let mut request = client.get(&url);
    if !api_key.expose_secret().is_empty() {
        request = request.bearer_auth(api_key.expose_secret());
    }
    let props: serde_json::Value = request
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|error| format!("GET {url}: {error}"))?
        .json()
        .await
        .map_err(|error| format!("reading {url} as JSON: {error}"))?;
    props["default_generation_settings"]["n_ctx"]
        .as_u64()
        .and_then(|count| u32::try_from(count).ok())
        .ok_or_else(|| format!("{url} reports no default_generation_settings.n_ctx"))
}
