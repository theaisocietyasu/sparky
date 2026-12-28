//! Canvas calendar feed: the link a student shares, and how reading it fails.

/// Longest feed link accepted.
const MAX_LINK_CHARS: usize = 512;

/// Path every Canvas user calendar feed starts with.
const FEED_PATH: &str = "/feeds/calendars/user_";

/// Feed failures. Reported to the model as text.
#[derive(Debug, thiserror::Error)]
pub enum CanvasError {
    /// The feed host could not be reached.
    #[error("Canvas could not be reached: {0}")]
    Unreachable(String),
    /// The feed host answered with an error status.
    #[error("Canvas refused the calendar feed ({0})")]
    Refused(u16),
    /// The feed was larger than the configured limit.
    #[error("the Canvas calendar feed is larger than {0} bytes")]
    TooLarge(usize),
}

// the link comes from a student and our server will open it, so its the same story as read_page:
// right host, right path, https, or no.
/// The feed link when it is an https Canvas user calendar feed on one of hosts, else why not.
pub fn feed_link(raw: &str, hosts: &[String]) -> Result<String, String> {
    let link = raw.trim();
    if link.is_empty() || link.chars().count() > MAX_LINK_CHARS {
        return Err("the link is empty or too long".into());
    }
    let parsed = url::Url::parse(link).map_err(|_| "that is not a link".to_owned())?;
    if parsed.scheme() != "https" {
        return Err("the link must start with https://".into());
    }
    if !parsed.username().is_empty() || parsed.password().is_some() || parsed.port().is_some() {
        return Err("the link must not carry a user name, password or port".into());
    }
    let host = parsed.host_str().unwrap_or_default().to_ascii_lowercase();
    if !hosts
        .iter()
        .any(|allowed| allowed.eq_ignore_ascii_case(&host))
    {
        return Err(format!("the link must be on {}", hosts.join(" or ")));
    }
    let path = parsed.path();
    if !path.starts_with(FEED_PATH) || !path.to_ascii_lowercase().ends_with(".ics") {
        return Err(
            "that is not a Canvas calendar feed link (Calendar, then Calendar Feed)".into(),
        );
    }
    Ok(parsed.to_string())
}

// students just paste the link into the chat. we catch it here before the model or the trace ever
// see it, because whoever has the link can read the calendar.
/// The first Canvas feed link in a message, as written and as checked.
pub fn feed_in(message: &str, hosts: &[String]) -> Option<(String, String)> {
    message.split_whitespace().find_map(|word| {
        let raw = word.trim_matches(|character: char| {
            matches!(character, '<' | '>' | '(' | ')' | '"' | '\'' | ',' | '.')
        });
        feed_link(raw, hosts)
            .ok()
            .map(|link| (raw.to_owned(), link))
    })
}
