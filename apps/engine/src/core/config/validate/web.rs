//! The web page: the Discord sign-in, the page it is served to, and the home chat.

use secrecy::ExposeSecret;
use url::Url;

use super::{ensure, is_blank};
use crate::core::config::{Config, ConfigError, Home, Web};

/// Rejects a sign-in that could not finish, and a home chat that could not sort its messages.
pub(super) fn validate(config: &Config) -> Result<(), ConfigError> {
    if config.web.enabled {
        validate_sign_in(&config.web)?;
        validate_origins(&config.web, &config.http.cors_origins)?;
    }
    if config.home.threads {
        validate_home(&config.home)?;
    }
    Ok(())
}

fn validate_sign_in(web: &Web) -> Result<(), ConfigError> {
    let id = web.discord_client_id.as_deref();
    let secret = web.discord_client_secret.as_ref();
    let has_id = id.is_some_and(|id| !is_blank(id));
    let has_secret = secret.is_some_and(|secret| !is_blank(secret.expose_secret()));
    ensure(
        has_id && has_secret,
        "web: set SPARKY_WEB__DISCORD_CLIENT_ID and SPARKY_WEB__DISCORD_CLIENT_SECRET",
    )?;
    web.decode_key()?;
    ensure(
        is_https_url(web.public()),
        "web: set SPARKY_WEB__PUBLIC_URL, the https URL of this engine",
    )?;
    ensure(
        is_https_url(web.site()),
        "web: set SPARKY_WEB__SITE_URL, the https origin of the page",
    )?;
    ensure(
        web.session_hours > 0 && web.timeout_secs > 0 && !is_blank(&web.cookie_name),
        "web: session_hours, timeout_secs and cookie_name must be set",
    )
}

/// The page may call the engine from the browser, and no other site may.
fn validate_origins(web: &Web, origins: &[String]) -> Result<(), ConfigError> {
    ensure(
        origins
            .iter()
            .any(|origin| origin.trim_end_matches('/') == web.site()),
        "web: http.cors_origins must list SPARKY_WEB__SITE_URL",
    )?;
    ensure(
        !origins.iter().any(|origin| origin == "*"),
        "web: http.cors_origins must not be * while the web sign-in is on",
    )
}

fn validate_home(home: &Home) -> Result<(), ConfigError> {
    ensure(
        !is_blank(&home.route_prompt),
        "home.route_prompt is empty; give the choice its instructions or set home.threads = false",
    )?;
    ensure(
        home.route_max_tokens > 0 && home.route_timeout_secs > 0,
        "home.route_max_tokens and home.route_timeout_secs must be at least 1",
    )
}

/// Whether a text is an https URL. A session cookie never goes over plain http.
fn is_https_url(text: &str) -> bool {
    text.starts_with("https://") && Url::parse(text).is_ok()
}
