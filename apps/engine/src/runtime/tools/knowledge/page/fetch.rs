//! Fetching one public page.

use std::time::Duration;

use reqwest::header::{ACCEPT, CONTENT_TYPE, HeaderName, LOCATION, USER_AGENT};
use reqwest::redirect::Policy;
use reqwest::{Client, Response, Url};

use super::address::{parse_url, resolve_public};
use crate::core::config::ReadPage;
use crate::core::types::tools::ToolError;
use crate::runtime::tools::http;

/// What we would like to get, best first.
const ACCEPTED: &str = "text/html,text/plain;q=0.9,*/*;q=0.5";

/// A page as it came back.
pub(super) struct FetchedPage {
    /// Where it was in the end, after the redirects.
    pub(super) url: Url,
    /// Its content type in lowercase, empty when the server sent none.
    pub(super) content_type: String,
    /// The body as text, cut at the byte limit.
    pub(super) body: String,
}

/// Fetches public pages within the limits of the config.
pub(super) struct PageFetcher {
    timeout: Duration,
    max_bytes: usize,
    max_redirects: usize,
    user_agent: String,
}

impl PageFetcher {
    /// A fetcher with the limits of the config.
    pub(super) fn new(config: &ReadPage) -> Self {
        Self {
            timeout: Duration::from_secs(config.timeout_secs),
            max_bytes: config.max_bytes,
            max_redirects: config.max_redirects,
            user_agent: config.user_agent.clone(),
        }
    }

    // why follow the redirects by hand? because a nice public page can redirect to 127.0.0.1. so
    // every hop gets checked again like it was the first one.
    /// Fetches url, following redirects, with every hop checked to be public.
    pub(super) async fn fetch(&self, mut url: Url) -> Result<FetchedPage, ToolError> {
        for _ in 0..=self.max_redirects {
            let response = self.request(&url).await?;
            let status = response.status();
            if status.is_redirection() {
                url = next_hop(&url, &response)?;
                continue;
            }
            if !status.is_success() {
                return Err(ToolError::Failed(format!(
                    "{url} returned {}",
                    status.as_u16()
                )));
            }
            let content_type = header(&response, CONTENT_TYPE)
                .unwrap_or_default()
                .to_ascii_lowercase();
            return Ok(FetchedPage {
                url,
                content_type,
                body: self.read_body(response).await?,
            });
        }
        Err(ToolError::Failed(format!("{url} redirects too many times")))
    }

    /// Asks for url once, without following a redirect.
    async fn request(&self, url: &Url) -> Result<Response, ToolError> {
        let address = resolve_public(url).await?;
        let host = url.host_str().unwrap_or_default();
        let client = Client::builder()
            .timeout(self.timeout)
            .redirect(Policy::none())
            // we checked this exact ip, so connect to this exact ip. if the client looked the
            // name up a second time it could get a different answer than the one we checked.
            .resolve(host, address)
            .build()
            .map_err(ToolError::failed)?;
        client
            .get(url.clone())
            .header(USER_AGENT, &self.user_agent)
            .header(ACCEPT, ACCEPTED)
            .send()
            .await
            .map_err(|error| ToolError::Failed(format!("{url}: {}", http::failure(&error))))
    }

    /// The body as text, cut at max_bytes.
    async fn read_body(&self, mut response: Response) -> Result<String, ToolError> {
        let mut body = Vec::new();
        while body.len() < self.max_bytes {
            let chunk = response
                .chunk()
                .await
                .map_err(|error| ToolError::failed(http::failure(&error)))?;
            let Some(chunk) = chunk else {
                break;
            };
            body.extend_from_slice(&chunk);
        }
        body.truncate(self.max_bytes);
        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}

/// Where a redirect points, checked like any other URL.
fn next_hop(url: &Url, response: &Response) -> Result<Url, ToolError> {
    let next = header(response, LOCATION).and_then(|location| url.join(location).ok());
    match next {
        Some(next) => parse_url(next.as_str()),
        None => Err(ToolError::Failed(format!("{url} redirects nowhere"))),
    }
}

/// A response header as text.
fn header(response: &Response, name: HeaderName) -> Option<&str> {
    response.headers().get(name)?.to_str().ok()
}
