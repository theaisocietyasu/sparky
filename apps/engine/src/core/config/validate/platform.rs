//! The platform: its address, the token, and the settings it accepts.

use secrecy::ExposeSecret;

use super::{ensure, is_blank, is_web_url};
use crate::core::config::{Config, ConfigError};

/// Longest hold the platform keeps a pending action, in seconds.
const MAX_CONFIRMATION_TTL_SECS: u64 = 86_400;

/// Rejects a platform section the engine cannot reach, or settings the platform does not accept.
pub(super) fn validate(config: &Config) -> Result<(), ConfigError> {
    let platform = &config.platform;
    let url = platform.url.as_deref().unwrap_or_default().trim();
    ensure(
        is_web_url(url),
        "set SPARKY_PLATFORM__URL, an http or https URL",
    )?;
    let token = platform.token.as_ref().map(ExposeSecret::expose_secret);
    ensure(
        token.is_some_and(|token| !is_blank(token)),
        "set SPARKY_PLATFORM__TOKEN, the platform machine token",
    )?;
    ensure(
        platform.timeout_secs > 0,
        "platform.timeout_secs must be at least 1",
    )?;
    ensure(
        platform.mcp_endpoint().is_none_or(is_web_url),
        "platform.mcp_url must be an http or https URL",
    )?;
    ensure(
        (1..=MAX_CONFIRMATION_TTL_SECS).contains(&config.agent.confirmation_ttl_secs),
        format!(
            "agent.confirmation_ttl_secs must be from 1 to {MAX_CONFIRMATION_TTL_SECS} on the platform"
        ),
    )?;
    for (key, prefixes) in [
        ("platform.mcp_private", &platform.mcp_private),
        ("platform.mcp_skip", &platform.mcp_skip),
    ] {
        ensure(
            !prefixes.iter().any(|prefix| is_blank(prefix)),
            format!("{key} holds an empty prefix, which would match every tool"),
        )?;
    }
    Ok(())
}
