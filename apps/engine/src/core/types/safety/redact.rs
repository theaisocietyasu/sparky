//! Masking of values on their way into a trace or a span attribute.

// traces are for debugging, and debugging doesnt need anybodys password or grades. so secrets get
// replaced by their key name, and private tool results only leave their length behind. thats
// still enough to see "the tool answered and it was long".

use serde_json::{Map, Value};

/// Key fragments that mark a value as a secret, in arguments and in text alike.
const SECRET_KEYS: [&str; 6] = [
    "password",
    "token",
    "secret",
    "cookie",
    "authorization",
    "api_key",
];

/// What a secret is replaced by.
const REDACTED: &str = "[redacted]";

/// Stands in for the result of an authenticated tool: only its length reaches a trace.
pub(crate) fn masked(text: &str) -> String {
    format!("[authenticated result, {} chars]", text.chars().count())
}

/// Masks values that follow a secret-looking key in free text.
pub(crate) fn redact_text(text: &str) -> String {
    let mut redacted = String::with_capacity(text.len());
    for line in text.lines() {
        match secret_start(line) {
            Some(start) => {
                redacted.push_str(&line[..start]);
                redacted.push(' ');
                redacted.push_str(REDACTED);
            }
            None => redacted.push_str(line),
        }
        redacted.push('\n');
    }
    if !text.ends_with('\n') {
        redacted.pop();
    }
    redacted
}

/// Where the secret in a line starts: behind the first : or = after a secret-looking key.
fn secret_start(line: &str) -> Option<usize> {
    let lower = line.to_ascii_lowercase();
    let mut key_end: Option<usize> = None;
    for key in SECRET_KEYS {
        if let Some(at) = lower.find(key) {
            let end = at + key.len();
            key_end = Some(key_end.map_or(end, |first| first.min(end)));
        }
    }
    let key_end = key_end?;
    let separator = line[key_end..].find([':', '='])?;
    let start = key_end + separator + 1;
    let has_value = !line[start..].trim().is_empty();
    has_value.then_some(start)
}

/// Whether an argument name looks like it holds a secret.
fn is_secret(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SECRET_KEYS.iter().any(|key| lower.contains(key))
}

/// Drops argument values whose key looks like a secret before they reach the trace.
pub(crate) fn redact(value: &Value) -> Value {
    match value {
        Value::Object(fields) => {
            let mut redacted = Map::new();
            for (name, inner) in fields {
                let shown = if is_secret(name) {
                    Value::from(REDACTED)
                } else {
                    redact(inner)
                };
                redacted.insert(name.clone(), shown);
            }
            Value::Object(redacted)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact).collect()),
        other => other.clone(),
    }
}

/// JSON for a span attribute. A value that will not serialize is recorded as unserializable.
pub(crate) fn json<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_string(value)
        .unwrap_or_else(|error| format!("{{\"unserializable\":{:?}}}", error.to_string()))
}
