//! search_papers: academic paper search over the Semantic Scholar graph API. No key.

use std::fmt::Write as _;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::core::config::Papers as PapersConfig;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::args::require_text;
use crate::runtime::tools::http;
use crate::runtime::tools::output::structured;
use crate::runtime::tools::text::cut;

/// Name of the paper search tool.
pub const SEARCH_PAPERS: &str = "search_papers";

/// Longest abstract kept, in characters.
const ABSTRACT_CHARS: usize = 320;

/// Most authors named per paper.
const MAX_AUTHORS: usize = 4;

/// Searches Semantic Scholar for papers matching a query.
pub struct PapersTool {
    http: reqwest::Client,
    base_url: String,
    max_items: usize,
}

/// The search response.
#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default = "Vec::new")]
    data: Vec<RawPaper>,
}

/// One paper as the API returns it.
#[derive(Debug, Deserialize)]
struct RawPaper {
    #[serde(default)]
    title: Option<String>,
    #[serde(default)]
    authors: Vec<RawAuthor>,
    #[serde(default)]
    year: Option<i64>,
    #[serde(default, rename = "abstract")]
    abstract_: Option<String>,
    #[serde(default)]
    url: Option<String>,
}

/// One author on a paper.
#[derive(Debug, Deserialize)]
struct RawAuthor {
    #[serde(default)]
    name: Option<String>,
}

#[async_trait]
impl Tool for PapersTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: SEARCH_PAPERS.to_owned(),
            description: "Search academic papers on Semantic Scholar by topic, title, or author. \
                          Returns titles, authors, year, and a short abstract."
                .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "query": {"type": "string", "description": "What to search for, in keywords."}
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
            &format!("{}/paper/search", self.base_url),
            &[
                ("query", query),
                ("limit", &self.max_items.to_string()),
                ("fields", "title,authors,year,abstract,url"),
            ],
        )
        .map_err(ToolError::failed)?;
        let body = http::fetch_text(self.http.get(url), "semantic scholar").await?;
        from_json(query, &body, self.max_items).map_err(ToolError::Failed)
    }
}

/// Renders a search reply from a raw JSON body. Err when the body is not the expected shape.
pub(crate) fn from_json(query: &str, body: &str, max: usize) -> Result<ToolOutput, String> {
    let response: SearchResponse = serde_json::from_str(body)
        .map_err(|error| format!("semantic scholar sent an odd reply: {error}"))?;
    let mut papers = response.data;
    papers.truncate(max);
    Ok(render(query, &papers))
}

/// The reply for a search.
fn render(query: &str, papers: &[RawPaper]) -> ToolOutput {
    let mut text = if papers.is_empty() {
        format!("No papers found for {query:?}.")
    } else {
        format!("{} papers for {query:?}:", papers.len())
    };
    for paper in papers {
        text.push_str(&render_paper(paper));
    }
    let titles: Vec<&str> = papers
        .iter()
        .map(|paper| paper.title.as_deref().unwrap_or_default())
        .collect();
    ToolOutput {
        content: text.trim_end().to_owned(),
        data: structured(&titles),
        sources: Vec::new(),
    }
}

/// One paper: title, year and authors, then the abstract and the link when it has them.
fn render_paper(paper: &RawPaper) -> String {
    let mut text = format!("\n- {}", paper.title.as_deref().unwrap_or("untitled"));
    if let Some(year) = paper.year {
        let _ = write!(text, " ({year})");
    }
    let authors: Vec<&str> = paper
        .authors
        .iter()
        .filter_map(|author| author.name.as_deref())
        .take(MAX_AUTHORS)
        .collect();
    if !authors.is_empty() {
        let _ = write!(text, " by {}", authors.join(", "));
    }
    if let Some(summary) = &paper.abstract_
        && !summary.trim().is_empty()
    {
        let _ = write!(text, "\n  {}", cut(summary, ABSTRACT_CHARS, "..."));
    }
    if let Some(url) = &paper.url {
        let _ = write!(text, "\n  {url}");
    }
    text
}

/// The paper search tool.
pub fn tools(config: &PapersConfig) -> Result<Vec<Arc<dyn Tool>>, String> {
    Ok(vec![Arc::new(PapersTool {
        http: http::client(Duration::from_secs(config.timeout_secs))?,
        base_url: config.base_url.trim_end_matches('/').to_owned(),
        max_items: config.max_items,
    })])
}
