//! Shortening and tidying text, the one place for it.

// everything we show, store or send to the model has a limit, so nearly every folder has to cut
// text somewhere. the names say which part goes: cut keeps the start, cut_front the end,
// cut_middle both ends.

/// Shows that text was cut there.
const ELLIPSIS: char = '\u{2026}';

/// Text on one line, every run of whitespace a single space.
pub fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// At most max characters of text, with mark behind it when something was cut.
pub fn cut(text: &str, max: usize, mark: &str) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let mut kept: String = text.chars().take(max).collect();
    kept.push_str(mark);
    kept
}

/// The start of text in at most max characters, the ellipsis of a cut included.
pub fn cut_to_fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().take(max.saturating_sub(1)).collect();
    format!("{}{ELLIPSIS}", kept.trim_end())
}

/// The end of text in at most max characters, the ellipsis of a cut included.
pub fn cut_front(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if count <= max {
        return text.to_owned();
    }
    let kept: String = text.chars().skip(count - max.saturating_sub(1)).collect();
    format!("{ELLIPSIS}{}", kept.trim_start())
}

// keep the start and the end, cut the middle. why? the start says what ran, and the error is
// always in the last lines.
/// The start and the end of text, max characters in all, saying how many were cut between them. 0 is no limit.
pub fn cut_middle(text: &str, max: usize) -> String {
    let count = text.chars().count();
    if max == 0 || count <= max {
        return text.to_owned();
    }
    let head_len = max.div_ceil(2);
    let tail_len = max - head_len;
    let dropped = count - max;
    let head: String = text.chars().take(head_len).collect();
    let tail: String = text.chars().skip(count - tail_len).collect();
    format!("{head}\n[{dropped} characters cut]\n{tail}")
}

/// The start of text in at most max bytes, with an ellipsis behind a cut.
pub fn cut_bytes(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    // rust strings are bytes, and an emoji is 4 of them. cut in the middle and it panics, so
    // walk back to the start of a character.
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}{ELLIPSIS}", &text[..end])
}

/// The singular form for a count of one, the plural otherwise.
pub fn plural(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 { one } else { many }
}
