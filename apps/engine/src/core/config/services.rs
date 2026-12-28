//! Settings that name an external endpoint or a credential.

use secrecy::SecretString;
use serde::Deserialize;

use super::non_empty;

/// Process-level settings.
#[derive(Debug, Deserialize)]
pub struct App {
    /// development, staging, or production.
    pub env: String,
    /// Bind address for the HTTP server.
    pub http_addr: String,
    /// tracing filter directive, e.g. info,sparky=debug.
    pub log_level: String,
}

/// Client authentication.
#[derive(Debug, Deserialize)]
pub struct Engine {
    /// Bearer token every /chat caller must present.
    pub service_token: SecretString,
}

/// The guild this engine serves.
#[derive(Debug, Deserialize)]
pub struct Discord {
    /// The one guild this deployment serves.
    pub guild_id: u64,
}

/// The platform that holds conversations, memories, the profile, confirmations, knowledge and accounts.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Platform {
    /// Platform root URL, for example https://platform.example.org. Routes sit under /api.
    pub url: Option<String>,
    /// Machine token, plat_ followed by the secret. The platform takes the organization from it.
    pub token: Option<SecretString>,
    /// Budget for one platform call. A live query uses what is left of the request instead.
    pub timeout_secs: u64,
    /// Platform MCP endpoint, for example http://127.0.0.1:8001/mcp. Empty registers no platform tools.
    pub mcp_url: Option<String>,
    /// Platform tool names to register, such as org.info; empty registers every tool the token allows.
    pub mcp_tools: Vec<String>,
    /// Prefixes of platform tool names whose results belong to one member. Such a tool runs only
    /// in a direct message, reads as ReadAuthenticated, and gets the caller as discord_id.
    pub mcp_private: Vec<String>,
    /// Prefixes of platform tool names never registered. The engine serves these itself.
    pub mcp_skip: Vec<String>,
}

impl Default for Platform {
    fn default() -> Self {
        Self {
            url: None,
            token: None,
            timeout_secs: 10,
            mcp_url: None,
            mcp_tools: Vec::new(),
            mcp_private: Vec::new(),
            mcp_skip: vec!["batch".into(), "search".into(), "modules.".into()],
        }
    }
}

impl Platform {
    /// The MCP endpoint when platform tools are on: mcp_url not empty.
    pub fn mcp_endpoint(&self) -> Option<&str> {
        non_empty(self.mcp_url.as_deref())
    }
}

/// Trace export to Phoenix.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Telemetry {
    /// Phoenix base URL; unset or empty disables trace export.
    pub phoenix_url: Option<String>,
    /// Bearer token for a Phoenix that authenticates. Empty sends no Authorization header.
    pub phoenix_api_key: SecretString,
    /// Phoenix web address the admin traces link to; unset or empty leaves them unlinked.
    pub phoenix_ui_url: Option<String>,
    /// The Phoenix project exported spans land in.
    pub project_name: String,
    /// gen_ai.provider.name on model spans.
    pub provider_name: String,
    /// service.name on exported spans. Defaults to the name of the binary.
    pub service_name: Option<String>,
    /// Fraction of traces exported, 0.0 to 1.0.
    pub sample_ratio: f64,
    /// Budget for one export batch.
    pub export_timeout_secs: u64,
    /// Only spans whose target starts with this are exported. Defaults to the name of the binary.
    pub span_target_prefix: Option<String>,
}

impl Default for Telemetry {
    fn default() -> Self {
        Self {
            phoenix_url: None,
            phoenix_api_key: SecretString::from(""),
            phoenix_ui_url: None,
            project_name: "sparky".into(),
            provider_name: "llama.cpp".into(),
            service_name: None,
            sample_ratio: 1.0,
            export_timeout_secs: 10,
            span_target_prefix: None,
        }
    }
}
