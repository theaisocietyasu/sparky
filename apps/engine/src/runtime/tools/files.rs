//! Downloads the files a caller attached, from the allowed hosts only and within a byte cap.

// same worry as in knowledge/page but easier here: attachments only ever come from discord, so we
// can keep a short list of allowed hosts instead of checking addresses.

use async_trait::async_trait;

use super::http::{BodyError, read_capped};
use crate::core::traits::tools::files::FileSource;
use crate::core::types::agent::context::RequestContext;
use crate::core::types::conversation::file::{FileAttachment, FileError};

/// Fetches attachments over HTTPS from a fixed set of hosts.
pub struct HttpFiles {
    client: reqwest::Client,
    hosts: Vec<String>,
    max_bytes: u64,
}

impl HttpFiles {
    /// A fetcher reading from hosts, refusing anything over max_bytes.
    pub fn new(hosts: Vec<String>, max_bytes: u64) -> Result<Self, FileError> {
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(fetch_error)?;
        Ok(Self {
            client,
            hosts: hosts.into_iter().map(|host| host.to_lowercase()).collect(),
            max_bytes,
        })
    }

    /// Refuses a link that is not https or not on an allowed host.
    fn ensure_allowed(&self, link: &str) -> Result<(), FileError> {
        let url = url::Url::parse(link).map_err(fetch_error)?;
        let host = url.host_str().unwrap_or_default().to_lowercase();
        if url.scheme() != "https" || !self.hosts.contains(&host) {
            return Err(FileError::Host(host));
        }
        Ok(())
    }
}

#[async_trait]
impl FileSource for HttpFiles {
    async fn fetch(
        &self,
        ctx: &RequestContext,
        file: &FileAttachment,
    ) -> Result<Vec<u8>, FileError> {
        self.ensure_allowed(&file.url)?;
        let response = self
            .client
            .get(&file.url)
            .timeout(ctx.remaining())
            .send()
            .await
            .and_then(reqwest::Response::error_for_status)
            .map_err(fetch_error)?;
        read_capped(response, self.max_bytes)
            .await
            .map_err(|error| match error {
                BodyError::TooLarge => FileError::TooLarge(self.max_bytes),
                BodyError::Read(error) => fetch_error(error),
            })
    }
}

fn fetch_error(error: impl std::fmt::Display) -> FileError {
    FileError::Fetch(error.to_string())
}
