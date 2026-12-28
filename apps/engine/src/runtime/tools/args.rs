//! Reading the arguments of a call. A wrong one comes back as a sentence the model can act on.

use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::core::types::tools::ToolError;

/// The arguments as T, or what is wrong with them.
pub(crate) fn parse_args<T: DeserializeOwned>(args: Value) -> Result<T, ToolError> {
    serde_json::from_value(args).map_err(|error| ToolError::InvalidArguments(error.to_string()))
}

/// A text argument, trimmed. None when it is missing or blank.
pub(crate) fn find_text<'a>(args: &'a Value, name: &str) -> Option<&'a str> {
    let text = args.get(name)?.as_str()?.trim();
    if text.is_empty() { None } else { Some(text) }
}

/// A text argument the call cannot do without, trimmed.
pub(crate) fn require_text<'a>(args: &'a Value, name: &str) -> Result<&'a str, ToolError> {
    find_text(args, name).ok_or_else(|| ToolError::InvalidArguments(format!("{name} is required")))
}

// we show ids as [1a2b3c4d], and the model sometimes sends the brackets back too.
/// A short id as the model sends it back, without the brackets it was shown in.
pub(crate) fn clean_short_id(raw: &str) -> String {
    raw.trim().trim_matches(['[', ']']).to_lowercase()
}
