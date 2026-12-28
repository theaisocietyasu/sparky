//! Calendar feed client over reqwest: one GET, no redirects, body capped.

use std::time::Duration;

use async_trait::async_trait;
use reqwest::Client;
use reqwest::redirect::Policy;
use secrecy::{ExposeSecret, SecretString};

use crate::core::traits::tools::canvas::CanvasCalendar;
use crate::core::types::tools::canvas::CanvasError;
use crate::runtime::tools::http::{self, BodyError, read_capped};

/// Reads calendar feeds over HTTPS.
pub struct FeedClient {
    http: Client,
    max_bytes: usize,
}

impl FeedClient {
    /// Builds the client with a request budget, a body cap and the User-Agent it sends.
    pub fn new(timeout: Duration, max_bytes: usize, user_agent: &str) -> Result<Self, CanvasError> {
        // the user agent is not decoration. canvas sits behind cloudfront which answers 403 to
        // requests without one, and for a while that looked exactly like "your link expired".
        let http = Client::builder()
            .timeout(timeout)
            .user_agent(user_agent)
            .redirect(Policy::none())
            .build()
            .map_err(|error| unreachable_error(&error))?;
        Ok(Self { http, max_bytes })
    }
}

#[async_trait]
impl CanvasCalendar for FeedClient {
    async fn fetch(&self, link: &SecretString) -> Result<String, CanvasError> {
        let response = self
            .http
            .get(link.expose_secret())
            .send()
            .await
            .map_err(|error| unreachable_error(&error))?;
        let status = response.status();
        if !status.is_success() {
            return Err(CanvasError::Refused(status.as_u16()));
        }
        let body =
            read_capped(response, self.max_bytes as u64)
                .await
                .map_err(|error| match error {
                    BodyError::TooLarge => CanvasError::TooLarge(self.max_bytes),
                    BodyError::Read(error) => unreachable_error(&error),
                })?;
        Ok(String::from_utf8_lossy(&body).into_owned())
    }
}

/// A feed that could not be reached, without the link: the link is a secret.
fn unreachable_error(error: &reqwest::Error) -> CanvasError {
    CanvasError::Unreachable(http::failure(error).to_owned())
}
