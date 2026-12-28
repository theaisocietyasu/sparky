//! What the model reads about a remote tool: its schema and its description, trimmed.

use rmcp::model::Tool as RemoteTool;
use serde_json::{Map, Value};

use super::limits::McpLimits;

/// Schema keys that say nothing the model needs.
const NOISE: [&str; 4] = ["title", "examples", "$schema", "default"];

/// The schema the model sees, trimmed by the limits.
pub(super) fn model_schema(schema: Map<String, Value>, limits: &McpLimits) -> Value {
    let schema = compact_schema(Value::Object(schema), limits.max_schema_description_chars);
    if limits.required_props_only {
        required_only(schema)
    } else {
        schema
    }
}

/// The tool description cut to the limit.
pub(super) fn model_description(remote: &RemoteTool, limits: &McpLimits) -> String {
    let description = remote.description.as_deref().unwrap_or(&remote.name);
    first_chars(description, limits.max_tool_description_chars)
}

// tool schemas go into every single prompt. 40 tools with long descriptions are thousands of
// tokens before the student said a word, so we trim them.
/// Drops schema noise the model does not need: long descriptions, titles, examples, $schema.
pub fn compact_schema(value: Value, max_description: usize) -> Value {
    match value {
        Value::Object(map) => {
            let mut kept = Map::new();
            for (key, value) in map {
                if NOISE.contains(&key.as_str()) {
                    continue;
                }
                let value = match value {
                    Value::String(description) if key == "description" => {
                        Value::String(first_chars(&description, max_description))
                    }
                    value => compact_schema(value, max_description),
                };
                kept.insert(key, value);
            }
            Value::Object(kept)
        }
        Value::Array(items) => Value::Array(
            items
                .into_iter()
                .map(|item| compact_schema(item, max_description))
                .collect(),
        ),
        other => other,
    }
}

/// Keeps only the required properties of an object schema.
pub fn required_only(schema: Value) -> Value {
    let Value::Object(mut schema) = schema else {
        return schema;
    };
    let mut required: Vec<String> = Vec::new();
    if let Some(Value::Array(names)) = schema.get("required") {
        for name in names {
            required.extend(name.as_str().map(str::to_owned));
        }
    }
    if let Some(Value::Object(properties)) = schema.get_mut("properties") {
        properties.retain(|name, _| required.contains(name));
    }
    Value::Object(schema)
}

/// Removes one property from a schema and from its required list. True when it was there.
pub(super) fn take_property(schema: &mut Map<String, Value>, name: &str) -> bool {
    let mut removed = false;
    if let Some(Value::Object(properties)) = schema.get_mut("properties") {
        removed = properties.remove(name).is_some();
    }
    if let Some(Value::Array(required)) = schema.get_mut("required") {
        required.retain(|value| value.as_str() != Some(name));
    }
    removed
}

/// The first max characters of text.
fn first_chars(text: &str, max: usize) -> String {
    text.chars().take(max).collect()
}
