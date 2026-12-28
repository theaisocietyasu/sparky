//! The engine sandbox seen from the console: what it is running, and the two ways to stop it.

use std::collections::HashMap;
use std::time::Duration;

use secrecy::ExposeSecret as _;
use secrecy::SecretString;
use tokio::sync::mpsc::UnboundedSender;

use crate::core::config::Config;
use crate::core::types::{Event, SandboxCommand, SandboxReport};

/// Where the sandbox routes are and what they need.
#[derive(Debug, Clone)]
pub struct Endpoint {
    base: String,
    token: SecretString,
    every: Duration,
}

impl Endpoint {
    /// The endpoint from settings.
    pub fn from_config(config: &Config) -> Self {
        Self {
            base: config.engine.base_url.trim_end_matches('/').to_owned(),
            token: config.engine.service_token.clone(),
            every: Duration::from_secs(config.cli.health_interval_secs.max(1)),
        }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }

    /// The path of one container, with the name escaped so it can only name a container.
    fn container_url(&self, container: &str) -> String {
        let escaped: String = container
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.') {
                    character.to_string()
                } else {
                    format!("%{:02X}", character as u32 & 0xff)
                }
            })
            .collect();
        self.url(&format!("/sandbox/{escaped}"))
    }
}

fn build_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(2))
        .timeout(Duration::from_secs(4))
        .build()
        .map_err(|error| format!("sandbox client: {error}"))
}

/// Sends one request with the service token. An error here means nobody answered.
async fn send(
    request: reqwest::RequestBuilder,
    endpoint: &Endpoint,
) -> Result<reqwest::Response, String> {
    request
        .bearer_auth(endpoint.token.expose_secret())
        .send()
        .await
        .map_err(|error| format!("engine unreachable: {error}"))
}

/// Reads the sandbox forever on the configured interval, sending each report to the UI.
pub async fn poll(endpoint: Endpoint, event_sender: UnboundedSender<Event>) {
    let http = match build_client() {
        Ok(http) => http,
        Err(error) => {
            let _ = event_sender.send(Event::Sandbox(Err(error)));
            return;
        }
    };
    loop {
        if event_sender
            .send(Event::Sandbox(read_report(&http, &endpoint).await))
            .is_err()
        {
            return;
        }
        tokio::time::sleep(endpoint.every).await;
    }
}

async fn read_report(http: &reqwest::Client, endpoint: &Endpoint) -> Result<SandboxReport, String> {
    let response = send(http.get(endpoint.url("/sandbox")), endpoint).await?;
    if !response.status().is_success() {
        return Err(format!("engine answered {}", response.status()));
    }
    response
        .json::<SandboxReport>()
        .await
        .map_err(|error| format!("unreadable sandbox report: {error}"))
}

/// The commands still to write, oldest first, given the end state already written for each.
pub fn unwritten(commands: &[SandboxCommand], shown: &HashMap<u64, bool>) -> Vec<SandboxCommand> {
    commands
        .iter()
        .rev()
        .filter(|command| shown.get(&command.id) != Some(&command.ended()))
        .cloned()
        .collect()
}

/// Removes one session container. Its workspace goes with it.
pub async fn kill(endpoint: Endpoint, container: String) -> Result<String, String> {
    let request = build_client()?.delete(endpoint.container_url(&container));
    let response = send(request, &endpoint).await?;
    if response.status().is_success() {
        return Ok(format!("killed {container}"));
    }
    Err(format!("{container} was not killed: {}", response.status()))
}

/// Offers the sandbox to the agent, or stops offering it.
pub async fn switch(endpoint: Endpoint, on: bool) -> Result<String, String> {
    let request = build_client()?
        .post(endpoint.url("/sandbox/enabled"))
        .json(&serde_json::json!({ "enabled": on }));
    let response = send(request, &endpoint).await?;
    if response.status().is_success() {
        return Ok(if on {
            "the agent may use the sandbox".to_owned()
        } else {
            "the agent is no longer offered the sandbox".to_owned()
        });
    }
    Err(format!("the switch was refused: {}", response.status()))
}
