//! Configuration. Every external service and harness knob is configured here, nowhere else.

// settings come from two places: sparky.toml for everything you can show to people, and env
// variables for secrets and for what is different per machine. env wins. everything ends up in
// one typed struct, so a typo in a number crashes at boot and not at 3am.

mod admin;
mod error;
mod harness;
mod http;
mod integrations;
mod model;
mod services;
mod store;
mod text;
mod validate;
mod web;

use figment::Figment;
use figment::providers::{Env, Format, Toml};
use serde::Deserialize;

pub use self::admin::*;
pub use self::error::ConfigError;
pub use self::harness::*;
pub use self::http::*;
pub use self::integrations::*;
pub use self::model::*;
pub use self::services::*;
pub use self::store::*;
pub use self::text::non_empty;
pub use self::web::*;

/// TOML layer read when SPARKY_CONFIG_FILE is unset. Missing is not an error.
pub const DEFAULT_CONFIG_FILE: &str = "sparky.toml";

/// Root configuration, loaded from a TOML file and SPARKY_* environment variables.
#[derive(Debug, Deserialize)]
pub struct Config {
    /// Process-level settings.
    pub app: App,
    /// What clients must present to call the engine.
    pub engine: Engine,
    /// Discord bot settings.
    pub discord: Discord,
    /// Chat model endpoint.
    pub model: Model,
    /// OpenTelemetry export.
    #[serde(default)]
    pub telemetry: Telemetry,
    /// Loop limits and prompt budgets.
    #[serde(default)]
    pub agent: Agent,
    /// The text the harness writes around every prompt.
    #[serde(default)]
    pub prompt: Prompt,
    /// What the risk policy allows, denies, and holds for confirmation.
    #[serde(default)]
    pub policy: Policy,
    /// Which tools are registered.
    #[serde(default)]
    pub tools: Tools,
    /// How a Platform search runs.
    #[serde(default)]
    pub query: Query,
    /// How history that no longer fits is compacted.
    #[serde(default)]
    pub compaction: Compaction,
    /// What the guardrail refuses.
    #[serde(default)]
    pub guardrail: Guardrail,
    /// The check on answers written without tools.
    #[serde(default)]
    pub grounding: Grounding,
    /// How a sandboxed command runs.
    #[serde(default)]
    pub sandbox: SandboxSettings,
    /// JSONL trace recording.
    #[serde(default)]
    pub trace: Trace,
    /// HTTP surface limits.
    #[serde(default)]
    pub http: Http,
    /// MCP servers exposed as tools.
    #[serde(default)]
    pub mcp: Mcp,
    /// Canvas calendar feed integration.
    #[serde(default)]
    pub canvas: Canvas,
    /// The upcoming tool over tasks, reminders and Canvas.
    #[serde(default)]
    pub upcoming: Upcoming,
    /// Reminders and notifications.
    #[serde(default)]
    pub reminders: Reminders,
    /// Academic paper search.
    #[serde(default)]
    pub papers: Papers,
    /// Arithmetic and date math.
    #[serde(default)]
    pub calculate: Calculate,
    /// Changing settings in chat.
    #[serde(default)]
    pub settings: Settings,
    /// Searching earlier private chats.
    #[serde(default)]
    pub chat_search: ChatSearch,
    /// Notifications Sparky sends on its own.
    #[serde(default)]
    pub nudges: Nudges,
    /// Reading one public web page.
    #[serde(default)]
    pub read_page: ReadPage,
    /// Wikipedia lookups.
    #[serde(default)]
    pub wikipedia: Wikipedia,
    /// The platform that holds the knowledge base and the live queries.
    #[serde(default)]
    pub platform: Platform,
    /// Where conversations, memories and pending actions live.
    #[serde(default)]
    pub store: Store,
    /// What Sparky remembers and the key that seals sensitive memories.
    #[serde(default)]
    pub memory: MemorySettings,
    /// Discord sign-in for the web page.
    #[serde(default)]
    pub web: Web,
    /// The home chat of the web page.
    #[serde(default)]
    pub home: Home,
    /// The admin surface.
    #[serde(default)]
    pub admin: Admin,
}

// if we rename a setting and somebody still has the old one, it would be ignored silently and
// sparky runs with the default. so we stop and say what the new name is.
/// Settings that moved to another section. A variable named here fails boot.
const RENAMED: [(&str, &str); 3] = [
    ("SPARKY_AGENT__TRACE_DIR", "SPARKY_TRACE__DIR"),
    ("SPARKY_MODEL__THINKING", "SPARKY_AGENT__THINKING__MODE"),
    ("SPARKY_TOOLS__QUERY_SOURCE", "SPARKY_TOOLS__SEARCH"),
];

impl Config {
    /// The tenant everything is stored under: the one Discord guild this engine serves.
    pub fn tenant(&self) -> String {
        self.discord.guild_id.to_string()
    }

    /// Fails on a variable that has moved, naming what replaced it.
    pub fn reject_renamed(is_set: impl Fn(&str) -> bool) -> Result<(), ConfigError> {
        match RENAMED.into_iter().find(|(old, _)| is_set(old)) {
            Some((old, new)) => Err(ConfigError::Invalid(format!(
                "{old} moved to {new}; set that instead"
            ))),
            None => Ok(()),
        }
    }

    /// Loads the TOML layer then SPARKY_* variables, __ separating nesting: SPARKY_PLATFORM__URL.
    pub fn load() -> Result<Self, ConfigError> {
        Self::reject_renamed(|key| std::env::var_os(key).is_some())?;
        let path =
            std::env::var("SPARKY_CONFIG_FILE").unwrap_or_else(|_| DEFAULT_CONFIG_FILE.to_owned());
        let config: Self = Figment::new()
            .merge(Toml::file(path))
            .merge(Env::prefixed("SPARKY_").split("__"))
            .extract()
            .map_err(|error| ConfigError::Load(error.to_string()))?;
        config.validate()?;
        Ok(config)
    }

    /// System instructions: prompt.system_file, else prompt.system, else fallback.
    pub fn system_prompt(&self, fallback: &str) -> Result<String, ConfigError> {
        if let Some(path) = non_empty(self.prompt.system_file.as_deref()) {
            let text = std::fs::read_to_string(path).map_err(|error| {
                ConfigError::Invalid(format!("prompt.system_file {path}: {error}"))
            })?;
            return Ok(text.trim().to_owned());
        }
        let text = non_empty(self.prompt.system.as_deref()).unwrap_or(fallback);
        Ok(text.to_owned())
    }
}
