//! Integrations over public sources, and arithmetic. None of them needs to know who asks.

use serde::Deserialize;

/// Academic paper search over Semantic Scholar. No key; a public read.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Papers {
    /// Whether the paper search tool is registered at boot.
    pub enabled: bool,
    /// Base URL of the Semantic Scholar graph API, no trailing path.
    pub base_url: String,
    /// Budget for one request.
    pub timeout_secs: u64,
    /// Most papers returned to the model.
    pub max_items: usize,
}

impl Default for Papers {
    fn default() -> Self {
        Self {
            enabled: true,
            base_url: "https://api.semanticscholar.org/graph/v1".into(),
            timeout_secs: 20,
            max_items: 5,
        }
    }
}

/// Reading one public web page by URL. Private and local addresses are refused.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct ReadPage {
    /// Whether the read_page tool is registered at boot.
    pub enabled: bool,
    /// Budget for one request.
    pub timeout_secs: u64,
    /// Most bytes of a page downloaded.
    pub max_bytes: usize,
    /// Most characters of page text returned to the model.
    pub max_chars: usize,
    /// Redirects followed, each checked to be public.
    pub max_redirects: usize,
    /// User agent sent with each request.
    pub user_agent: String,
    /// Whether each page read is sent to the platform to save and refresh.
    pub save_pages: bool,
}

impl Default for ReadPage {
    fn default() -> Self {
        Self {
            enabled: true,
            timeout_secs: 15,
            max_bytes: 2_000_000,
            max_chars: 6_000,
            max_redirects: 5,
            user_agent: "Mozilla/5.0 (compatible; SparkyAI/2.0; ASU student copilot)".into(),
            save_pages: true,
        }
    }
}

/// Wikipedia lookups over the MediaWiki API. No key; a public read.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Wikipedia {
    /// Whether the Wikipedia tool is registered at boot.
    pub enabled: bool,
    /// The MediaWiki API endpoint.
    pub base_url: String,
    /// Budget for one request.
    pub timeout_secs: u64,
    /// Most characters of the summary returned to the model.
    pub max_chars: usize,
}

impl Default for Wikipedia {
    fn default() -> Self {
        Self {
            enabled: true,
            base_url: "https://en.wikipedia.org/w/api.php".into(),
            timeout_secs: 20,
            max_chars: 1500,
        }
    }
}

/// Arithmetic and date math the model hands off instead of working out itself.
#[derive(Debug, Deserialize)]
#[serde(default)]
pub struct Calculate {
    /// Whether the calculate tool is registered at boot.
    pub enabled: bool,
}

impl Default for Calculate {
    fn default() -> Self {
        Self { enabled: true }
    }
}
