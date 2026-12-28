//! Reading settings that are text: empty ones, and keys written in base64.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use secrecy::{ExposeSecret, SecretString};

use super::ConfigError;

/// Length of every key in the config, in bytes.
pub const KEY_BYTES: usize = 32;

// an env variable set to nothing still arrives as an empty text. for us empty means not set.
/// The trimmed text of an optional setting, None when it is missing or empty.
pub fn non_empty(setting: Option<&str>) -> Option<&str> {
    setting.map(str::trim).filter(|text| !text.is_empty())
}

/// The key in the variable called name, or why it is unusable.
pub(super) fn decode_key(
    name: &str,
    key: Option<&SecretString>,
) -> Result<[u8; KEY_BYTES], ConfigError> {
    let Some(key) = key else {
        return Err(ConfigError::Invalid(format!(
            "set {name}, base64 of 32 random bytes (openssl rand -base64 32)"
        )));
    };
    let decoded = STANDARD
        .decode(key.expose_secret().trim())
        .map_err(|_| ConfigError::Invalid(format!("{name} is not base64")))?;
    decoded
        .try_into()
        .map_err(|_| ConfigError::Invalid(format!("{name} must decode to 32 bytes")))
}
