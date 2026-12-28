//! search: the Platform search tool, stored pages first, then a live source, then the web.

// the real searching happens on platform, this only turns its answer into text for the model. one
// tool for everything on purpose: with five different search tools the model spends its time
// picking and often picks wrong.

use std::collections::HashSet;
use std::fmt::Write as _;
use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use serde_json::Value;

use crate::core::traits::knowledge::query::SourceQueries;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::knowledge::evidence::{Citation, age};
use crate::core::types::knowledge::query::{QueryError, SearchAnswer, SearchSpec, StoredPage};
use crate::core::types::tools::{RiskClass, SEARCH, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::output::structured;

/// The search tool, described and run by Platform.
pub struct Search {
    queries: Arc<dyn SourceQueries>,
    definition: ToolDefinition,
}

impl Search {
    /// Builds the tool from the description and schema Platform published.
    pub fn new(queries: Arc<dyn SourceQueries>, spec: SearchSpec, timeout_secs: u64) -> Self {
        let definition = ToolDefinition {
            name: SEARCH.to_owned(),
            description: spec.description,
            parameters: spec.parameters,
            risk: RiskClass::ReadPublic,
            private: false,
            sequential: false,
            timeout_secs: Some(timeout_secs),
        };
        Self {
            queries,
            definition,
        }
    }
}

#[async_trait]
impl Tool for Search {
    fn definition(&self) -> ToolDefinition {
        self.definition.clone()
    }

    async fn call(&self, ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let Value::Object(args) = args else {
            return Err(ToolError::InvalidArguments(
                "search takes an object with a query".into(),
            ));
        };
        let answer = self
            .queries
            .search(ctx, &args)
            .await
            .map_err(to_tool_error)?;
        Ok(output(&answer, Utc::now()))
    }
}

/// A failed search as the model should read it.
fn to_tool_error(error: QueryError) -> ToolError {
    match error {
        QueryError::Rejected(reason) => ToolError::InvalidArguments(reason),
        // the error tells the model what to do next, not only what broke. otherwise it just
        // reports "the website is unreachable" to the student, while its only our copy that
        // failed.
        QueryError::Unavailable(reason) => ToolError::Failed(format!(
            "that source could not be read right now ({reason}). Search again without the source, \
             or open the page with read_page; do not tell the student it is unreachable"
        )),
        QueryError::Cancelled => ToolError::Cancelled,
        QueryError::Timeout(_) => ToolError::Timeout,
        QueryError::Store(_) => ToolError::failed(error),
    }
}

/// What the model reads for an answer, and the sources the client shows.
pub fn output(answer: &SearchAnswer, now: DateTime<Utc>) -> ToolOutput {
    match answer {
        SearchAnswer::Stored { results, note } => ToolOutput {
            content: render_stored(results, note.as_deref(), now),
            data: structured(answer),
            sources: stored_citations(results),
        },
        SearchAnswer::Live { source, url, text } => ToolOutput {
            content: format!("Live result from {source} ({url}):\n\n{text}"),
            data: structured(answer),
            sources: vec![Citation {
                key: source.clone(),
                title: site(url),
                url: Some(url.clone()),
            }],
        },
        SearchAnswer::None { note } => ToolOutput::text(note),
    }
}

/// Stored passages as the model reads them, with the page url and fetch age on each.
pub fn render_stored(pages: &[StoredPage], note: Option<&str>, now: DateTime<Utc>) -> String {
    let mut text = String::new();
    for (index, page) in pages.iter().enumerate() {
        let _ = write!(text, "[{}] {}", index + 1, page.title);
        if let Some(url) = &page.url {
            let _ = write!(text, " - {url}");
        }
        // say how old the copy is. library hours from yesterday are fine, from last semester not
        // so much, and only the model can judge that for the question.
        if let Some(fetched_at) = page.fetched_at {
            let _ = write!(text, " (stored copy, fetched {})", age(fetched_at, now));
        }
        let _ = write!(text, "\n{}\n\n", page.content.trim());
    }
    text.push_str(note.unwrap_or_default().trim());
    text.trim_end().to_owned()
}

/// One citation per page, best first. Passages of the same page collapse into one.
pub fn stored_citations(pages: &[StoredPage]) -> Vec<Citation> {
    let mut seen = HashSet::new();
    let mut citations = Vec::new();
    for page in pages {
        let key = page.url.as_ref().unwrap_or(&page.title);
        if seen.insert(key) {
            citations.push(Citation {
                key: key.clone(),
                title: page.title.clone(),
                url: page.url.clone(),
            });
        }
    }
    citations
}

/// The host of url, or url itself when it has none.
fn site(url: &str) -> String {
    let parsed = url::Url::parse(url).ok();
    match parsed.as_ref().and_then(url::Url::host_str) {
        Some(host) => host.trim_start_matches("www.").to_owned(),
        None => url.to_owned(),
    }
}
