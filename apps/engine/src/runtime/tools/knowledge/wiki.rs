//! wikipedia_lookup: the intro of the best-matching Wikipedia article. No key.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::core::config::Wikipedia as WikipediaConfig;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::args::require_text;
use crate::runtime::tools::http;
use crate::runtime::tools::output::structured;
use crate::runtime::tools::text::cut;

/// Name of the Wikipedia tool.
pub const WIKIPEDIA_LOOKUP: &str = "wikipedia_lookup";

/// Who we say we are. Wikipedia asks every client to name itself.
const USER_AGENT: &str = "SparkyAI/2.0 (ASU student copilot)";

/// Looks up the introduction of a Wikipedia article.
pub struct WikiTool {
    http: reqwest::Client,
    base_url: String,
    max_chars: usize,
}

/// The MediaWiki query response.
#[derive(Debug, Deserialize)]
struct WikiResponse {
    #[serde(default)]
    query: Option<WikiQuery>,
}

/// The pages a generator returned, keyed by page id.
#[derive(Debug, Deserialize)]
struct WikiQuery {
    #[serde(default)]
    pages: HashMap<String, WikiPage>,
}

/// One article page.
#[derive(Debug, Deserialize)]
struct WikiPage {
    #[serde(default)]
    index: i64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    extract: Option<String>,
}

#[async_trait]
impl Tool for WikiTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: WIKIPEDIA_LOOKUP.to_owned(),
            description: "Look up the introduction of the best-matching English Wikipedia article \
                          for a topic."
                .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "The subject to look up."}
                },
                "required": ["query"]
            }),
            risk: RiskClass::ReadPublic,
            private: false,
            sequential: false,
            timeout_secs: None,
        }
    }

    async fn call(&self, _ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let query = require_text(&args, "query")?;
        let url = reqwest::Url::parse_with_params(
            &self.base_url,
            &[
                ("action", "query"),
                ("format", "json"),
                ("prop", "extracts"),
                ("exintro", "1"),
                ("explaintext", "1"),
                ("redirects", "1"),
                ("generator", "search"),
                ("gsrsearch", query),
                ("gsrlimit", "1"),
            ],
        )
        .map_err(ToolError::failed)?;
        let request = self
            .http
            .get(url)
            .header(reqwest::header::USER_AGENT, USER_AGENT);
        let body = http::fetch_text(request, "wikipedia").await?;
        from_json(query, &body, self.max_chars).map_err(ToolError::Failed)
    }
}

/// Renders a lookup reply from a raw JSON body. Err when the body is not the expected shape.
pub(crate) fn from_json(query: &str, body: &str, max_chars: usize) -> Result<ToolOutput, String> {
    let response: WikiResponse = serde_json::from_str(body)
        .map_err(|error| format!("wikipedia sent an odd reply: {error}"))?;
    let Some((title, extract)) = best_page(response) else {
        return Ok(ToolOutput::text(format!(
            "No Wikipedia article found for {query:?}."
        )));
    };
    Ok(ToolOutput {
        content: format!("{title}\n\n{}", cut(&extract, max_chars, "...")),
        data: structured(&title),
        sources: Vec::new(),
    })
}

/// The title and introduction of the best match, when it has an introduction.
fn best_page(response: WikiResponse) -> Option<(String, String)> {
    let pages = response.query?.pages.into_values();
    let page = pages.min_by_key(|page| page.index)?;
    let extract = page.extract?;
    if extract.trim().is_empty() {
        return None;
    }
    Some((page.title, extract))
}

/// The Wikipedia lookup tool.
pub fn tools(config: &WikipediaConfig) -> Result<Vec<Arc<dyn Tool>>, String> {
    Ok(vec![Arc::new(WikiTool {
        http: http::client(Duration::from_secs(config.timeout_secs))?,
        base_url: config.base_url.clone(),
        max_chars: config.max_chars,
    })])
}
