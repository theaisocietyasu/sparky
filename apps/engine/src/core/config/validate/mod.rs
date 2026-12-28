//! Refuses settings that parse but cannot work, one file per part of the config.

// types catch "abc" where a number should be. this catches numbers that are fine alone but
// make no sense together. every check is one line: what has to be true, and what we say if not.

mod agent;
mod integrations;
mod platform;
mod sandbox;
mod store;
mod tools;
mod web;

use url::Url;

use super::{Admin, Config, ConfigError, Telemetry};

impl Config {
    /// Rejects combinations that would leave the engine unable to answer.
    pub fn validate(&self) -> Result<(), ConfigError> {
        agent::validate(self)?;
        validate_telemetry(&self.telemetry)?;
        sandbox::validate(&self.sandbox)?;
        tools::validate(&self.mcp)?;
        integrations::validate(self)?;
        platform::validate(self)?;
        store::validate(&self.store, &self.memory)?;
        web::validate(self)?;
        validate_admin(&self.admin)
    }
}

/// Refuses the config with this reason when ok is false.
fn ensure(ok: bool, reason: impl Into<String>) -> Result<(), ConfigError> {
    if ok {
        Ok(())
    } else {
        Err(ConfigError::Invalid(reason.into()))
    }
}

/// Whether a text holds nothing but spaces.
fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// Whether a text is a URL that can be called over the web.
fn is_web_url(text: &str) -> bool {
    let has_scheme = text.starts_with("https://") || text.starts_with("http://");
    has_scheme && Url::parse(text).is_ok()
}

/// Rejects telemetry settings that cannot export.
fn validate_telemetry(telemetry: &Telemetry) -> Result<(), ConfigError> {
    ensure(
        (0.0..=1.0).contains(&telemetry.sample_ratio),
        format!(
            "telemetry.sample_ratio must be between 0 and 1, got {}",
            telemetry.sample_ratio
        ),
    )?;
    ensure(
        !is_blank(&telemetry.provider_name),
        "telemetry.provider_name is empty",
    )?;
    ensure(
        !is_blank(&telemetry.project_name),
        "telemetry.project_name is empty",
    )
}

/// Rejects an admin page that could show or save nothing.
fn validate_admin(admin: &Admin) -> Result<(), ConfigError> {
    ensure(
        admin.max_instructions_chars > 0 && admin.history_limit > 0 && admin.traces_limit > 0,
        "admin.max_instructions_chars, admin.history_limit and admin.traces_limit must be above 0",
    )
}
