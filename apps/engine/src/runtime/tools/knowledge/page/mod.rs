//! read_page: the text of one public web page. Private and local addresses are refused.
//! A page with text is suggested to the platform in the background, which may save it.

// address   which urls are safe to open from inside our network
// fetch     gets the page, one hop at a time
// html      turns it into text

pub mod address;
mod fetch;
pub mod html;

use std::sync::Arc;

use async_trait::async_trait;
use reqwest::Url;
use serde_json::{Value, json};

use self::address::parse_url;
use self::fetch::{FetchedPage, PageFetcher};
use self::html::{html_text, html_title, looks_like_html};
use crate::core::config::ReadPage;
use crate::core::traits::knowledge::discovery::Discovery;
use crate::core::traits::tools::Tool;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::knowledge::evidence::Citation;
use crate::core::types::tools::{RiskClass, ToolDefinition, ToolError, ToolOutput};
use crate::runtime::tools::args::require_text;
use crate::runtime::tools::text::{cut, one_line};

/// Name of the page reading tool.
pub const READ_PAGE: &str = "read_page";

/// Reads the text of a public web page.
pub struct ReadPageTool {
    fetcher: PageFetcher,
    /// Longest text handed back.
    max_chars: usize,
    /// Where the pages it reads are suggested.
    discovery: Option<Arc<dyn Discovery>>,
}

#[async_trait]
impl Tool for ReadPageTool {
    fn definition(&self) -> ToolDefinition {
        ToolDefinition {
            name: READ_PAGE.to_owned(),
            description: "Read the text of a public web page by its URL. Use it for any link the \
                          user gives you and for a page a search result points at."
                .to_owned(),
            parameters: json!({
                "type": "object",
                "properties": {
                    "url": {"type": "string", "description": "The full http or https URL of the page."}
                },
                "required": ["url"]
            }),
            risk: RiskClass::ReadPublic,
            private: false,
            sequential: false,
            timeout_secs: None,
        }
    }

    async fn call(&self, _ctx: &RequestContext, args: Value) -> Result<ToolOutput, ToolError> {
        let url = parse_url(require_text(&args, "url")?)?;
        let page = self.fetcher.fetch(url).await?;
        let (title, text) = read_text(&page)?;
        let url = page.url;
        let content = if text.is_empty() {
            format!("{title} ({url}) has no readable text. It may need a browser to load.")
        } else {
            self.suggest(&url);
            format!(
                "{title} ({url}):\n\n{}",
                cut(&text, self.max_chars, " [cut]")
            )
        };
        Ok(ToolOutput {
            content,
            data: None,
            sources: vec![Citation {
                key: READ_PAGE.to_owned(),
                title,
                url: Some(url.to_string()),
            }],
        })
    }
}

impl ReadPageTool {
    // if a student needed this page somebody else will too, so we tell platform about it and it
    // can save it. runs on the side, the answer doesnt wait for it.
    /// Sends url to the platform without waiting; a failure is logged only.
    fn suggest(&self, url: &Url) {
        let Some(discovery) = self.discovery.clone() else {
            return;
        };
        let mut page = url.clone();
        page.set_fragment(None);
        tokio::spawn(async move {
            if let Err(error) = discovery.suggest(page.as_str()).await {
                tracing::debug!(%error, "the platform did not take a page read");
            }
        });
    }
}

/// The title and the text of a page, or an error when it is an image, a PDF and so on.
fn read_text(page: &FetchedPage) -> Result<(String, String), ToolError> {
    let content_type = page.content_type.as_str();
    if content_type.contains("html") || looks_like_html(&page.body) {
        let title = html_title(&page.body).unwrap_or_else(|| host(&page.url));
        return Ok((title, html_text(&page.body)));
    }
    let is_text = content_type.is_empty()
        || content_type.starts_with("text/")
        || content_type.contains("json");
    if !is_text {
        return Err(ToolError::Failed(format!(
            "{} is {content_type}, not a page with text",
            page.url
        )));
    }
    Ok((host(&page.url), one_line(&page.body)))
}

/// The host of url, for a page with no title.
fn host(url: &Url) -> String {
    let host = url.host_str().unwrap_or_default();
    host.trim_start_matches("www.").to_owned()
}

/// The page reading tool.
pub fn tools(config: &ReadPage, discovery: Option<Arc<dyn Discovery>>) -> Vec<Arc<dyn Tool>> {
    vec![Arc::new(ReadPageTool {
        fetcher: PageFetcher::new(config),
        max_chars: config.max_chars,
        discovery,
    })]
}
