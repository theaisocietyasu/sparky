//! Turning HTML into text.

// not a real html parser, just enough to turn a page into text. skip script and style completely,
// block tags become a newline, the rest a space. the model doesnt care about anything else.

use crate::runtime::tools::text::one_line;

/// Elements whose content is never shown.
const HIDDEN: [&str; 6] = ["script", "style", "noscript", "svg", "template", "head"];

/// Tags that start a new line.
const BLOCKS: [&str; 10] = [
    "<p", "</p", "<br", "<div", "</div", "<li", "<h", "</h", "<tr", "</tr",
];

/// Characters at the start of a body that are looked at to tell whether it is HTML.
const SNIFF_CHARS: usize = 512;

/// Whether a body without a content type is HTML.
pub(super) fn looks_like_html(body: &str) -> bool {
    let start: String = body.chars().take(SNIFF_CHARS).collect();
    let start = start.to_ascii_lowercase();
    start.contains("<html") || start.contains("<!doctype html")
}

/// The text of the title element, when the page has one.
pub(crate) fn html_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let tag = find_from(&lower, 0, "<title")?;
    let start = find_from(&lower, tag, ">")? + 1;
    let end = find_from(&lower, start, "</title")?;
    let title = one_line(&decode_entities(&html[start..end]));
    if title.is_empty() { None } else { Some(title) }
}

/// The visible text of an HTML page: no scripts, styles or tags, entities decoded, spaces collapsed.
pub(crate) fn html_text(html: &str) -> String {
    // Lowercase ASCII keeps every byte where it was, so a position in one is a position in both.
    let lower = html.to_ascii_lowercase();
    let mut text = String::with_capacity(html.len() / 4);
    let mut position = 0;
    loop {
        let Some(tag) = find_from(&lower, position, "<") else {
            text.push_str(&html[position..]);
            break;
        };
        text.push_str(&html[position..tag]);
        let hidden = hidden_element(&lower[tag..]);
        // A hidden element ends at its closing tag, any other tag ends where it stands.
        let last_tag = match hidden {
            Some(name) => find_from(&lower, tag, &format!("</{name}")),
            None => Some(tag),
        };
        let Some(end) = last_tag.and_then(|last_tag| find_from(&lower, last_tag, ">")) else {
            break;
        };
        let breaks_line = hidden.is_none() && is_block(&lower[tag..end]);
        text.push(if breaks_line { '\n' } else { ' ' });
        position = end + 1;
    }
    decode_entities(&text)
        .lines()
        .map(one_line)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Where pattern starts, at or after position.
fn find_from(text: &str, position: usize, pattern: &str) -> Option<usize> {
    let found = text[position..].find(pattern)?;
    Some(position + found)
}

/// The hidden element that tag opens, when it opens one.
fn hidden_element(tag: &str) -> Option<&'static str> {
    HIDDEN.into_iter().find(|name| {
        let after_name = tag
            .strip_prefix('<')
            .and_then(|rest| rest.strip_prefix(name));
        // "<header>" starts with "<head" too, so the name has to end there.
        after_name
            .is_some_and(|rest| rest.starts_with(|next: char| next == '>' || next.is_whitespace()))
    })
}

/// Whether a tag starts a new line.
fn is_block(tag: &str) -> bool {
    BLOCKS.iter().any(|block| tag.starts_with(block))
}

/// Decodes the common HTML entities.
fn decode_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&apos;", "'")
        .replace("&mdash;", "-")
        .replace("&ndash;", "-")
        // &amp; has to be last. do it first and "&amp;lt;" turns into "&lt;" and then into "<",
        // decoded twice.
        .replace("&amp;", "&")
}
