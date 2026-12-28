//! The chat model: its endpoint, what one answer may cost, and how it samples.

use secrecy::SecretString;
use serde::Deserialize;
use serde_json::{Map, Number, Value};

use super::{ConfigError, non_empty};

/// Request field holding the chat template arguments.
pub const CHAT_TEMPLATE_KWARGS: &str = "chat_template_kwargs";
/// Chat template argument that turns reasoning on for one call.
pub const ENABLE_THINKING: &str = "enable_thinking";

/// Provider sampling parameters. Only the fields that are set are sent.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
pub struct Sampling {
    /// Nucleus sampling cutoff.
    pub top_p: Option<f64>,
    /// Keep only the k most likely tokens.
    pub top_k: Option<u32>,
    /// Drop tokens below this fraction of the probability of the top token.
    pub min_p: Option<f64>,
    /// Penalty applied to tokens already in the context.
    pub repeat_penalty: Option<f64>,
    /// OpenAI-style presence penalty.
    pub presence_penalty: Option<f64>,
    /// OpenAI-style frequency penalty.
    pub frequency_penalty: Option<f64>,
    /// Fixes sampling. Set it for eval.
    pub seed: Option<u64>,
    /// Stop sequences.
    pub stop: Vec<String>,
}

impl Sampling {
    /// The set fields as provider request keys.
    pub fn to_json(&self) -> Map<String, Value> {
        let mut fields = Map::new();
        for (key, value) in self.floats() {
            if let Some(number) = value.and_then(Number::from_f64) {
                fields.insert(key.to_owned(), Value::Number(number));
            }
        }
        if let Some(top_k) = self.top_k {
            fields.insert("top_k".to_owned(), Value::from(top_k));
        }
        if let Some(seed) = self.seed {
            fields.insert("seed".to_owned(), Value::from(seed));
        }
        if !self.stop.is_empty() {
            fields.insert("stop".to_owned(), Value::from(self.stop.clone()));
        }
        fields
    }

    /// The floating point fields by request key.
    pub(super) fn floats(&self) -> [(&'static str, Option<f64>); 5] {
        [
            ("top_p", self.top_p),
            ("min_p", self.min_p),
            ("repeat_penalty", self.repeat_penalty),
            ("presence_penalty", self.presence_penalty),
            ("frequency_penalty", self.frequency_penalty),
        ]
    }
}

/// Chat model served by llama-server (OpenAI-compatible).
#[derive(Debug, Deserialize)]
pub struct Model {
    /// OpenAI-compatible base URL, ending in /v1.
    pub base_url: String,
    /// API key for the endpoint.
    pub api_key: SecretString,
    /// Model name as served.
    pub name: String,
    /// Completion budget of a call that thinks: room for the reasoning and the answer.
    pub max_tokens: u32,
    /// Completion budget of a call that does not think.
    #[serde(default = "default_max_tokens_without_thinking")]
    pub max_tokens_without_thinking: u32,
    /// USD per million prompt tokens; zero for local serving.
    #[serde(default)]
    pub usd_per_m_prompt: f64,
    /// USD per million completion tokens; zero for local serving.
    #[serde(default)]
    pub usd_per_m_completion: f64,
    /// Sampling parameters sent with every completion.
    #[serde(default)]
    pub sampling: Sampling,
    /// Merged into the provider request over sampling as JSON. Thinking is set by agent.thinking.
    #[serde(default)]
    pub extra_params_json: Option<String>,
}

impl Model {
    /// Provider-specific request fields: sampling, then extra_params_json on top.
    pub fn additional_params(&self) -> Result<Value, ConfigError> {
        let mut params = self.sampling.to_json();
        if let Some(raw) = non_empty(self.extra_params_json.as_deref()) {
            params.extend(parse_extra_params(raw)?);
        }
        Ok(Value::Object(params))
    }
}

/// The extra request fields in extra_params_json. Thinking has its own setting, so it is refused here.
fn parse_extra_params(raw: &str) -> Result<Map<String, Value>, ConfigError> {
    let parsed: Value = serde_json::from_str(raw)
        .map_err(|error| ConfigError::Invalid(format!("model.extra_params_json: {error}")))?;
    let Value::Object(extra) = parsed else {
        return Err(ConfigError::Invalid(
            "model.extra_params_json must be a JSON object".into(),
        ));
    };
    match extra.get(CHAT_TEMPLATE_KWARGS) {
        Some(Value::Object(kwargs)) if kwargs.contains_key(ENABLE_THINKING) => {
            Err(ConfigError::Invalid(format!(
                "model.extra_params_json sets {ENABLE_THINKING}; set agent.thinking.mode"
            )))
        }
        None | Some(Value::Object(_)) => Ok(extra),
        Some(_) => Err(ConfigError::Invalid(format!(
            "model.extra_params_json {CHAT_TEMPLATE_KWARGS} must be a JSON object"
        ))),
    }
}

fn default_max_tokens_without_thinking() -> u32 {
    1_024
}
