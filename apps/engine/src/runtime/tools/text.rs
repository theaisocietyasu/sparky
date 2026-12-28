//! Cutting and cleaning the text a tool hands back.

/// Text on one line, every run of whitespace a single space.
pub(crate) fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// At most max characters of text, with mark behind it when something was cut.
pub(crate) fn cut(text: &str, max: usize, mark: &str) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut kept: String = text.chars().take(max).collect();
    kept.push_str(mark);
    kept
}
