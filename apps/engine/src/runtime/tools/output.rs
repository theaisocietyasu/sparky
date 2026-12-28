//! What a tool hands back beside its text.

use serde::Serialize;
use serde_json::Value;

/// The structured payload a tool hands back beside its text; unserializable values log, yield None.
pub(crate) fn structured<T: Serialize>(value: &T) -> Option<Value> {
    match serde_json::to_value(value) {
        Ok(value) => Some(value),
        Err(error) => {
            tracing::error!(%error, "tool payload would not serialize");
            None
        }
    }
}
