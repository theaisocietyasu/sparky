//! Reading an iCalendar feed: the dated events of a Canvas calendar.

use chrono::{DateTime, FixedOffset, NaiveDate, NaiveDateTime, TimeZone, Utc};

/// Characters of a date without a time, YYYYMMDD.
const DATE_CHARS: usize = 8;

/// One dated entry of the feed: an assignment due date or a calendar event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanvasItem {
    /// Title without the course suffix.
    pub title: String,
    /// Course code Canvas appends in brackets, when present.
    pub course: Option<String>,
    /// When it is due or starts.
    pub at: DateTime<Utc>,
    /// Whether the entry has a date and no time.
    pub all_day: bool,
    /// Link to the item in Canvas, when the feed gives one.
    pub url: Option<String>,
}

// an ics file is just lines like NAME;params:value between BEGIN:VEVENT and END:VEVENT. we only
// need three of them, so no library.
/// Every event of an iCalendar text. A TZID time is read at offset; a floating time too.
pub fn parse_ics(text: &str, offset: FixedOffset) -> Vec<CanvasItem> {
    let mut items = Vec::new();
    let mut current: Option<Draft> = None;
    for line in unfold(text) {
        let Some((head, value)) = line.split_once(':') else {
            continue;
        };
        let (name, params) = head.split_once(';').unwrap_or((head, ""));
        let name = name.to_ascii_uppercase();
        if name == "BEGIN" && value == "VEVENT" {
            current = Some(Draft::default());
        } else if name == "END" && value == "VEVENT" {
            let finished = current.take().and_then(|draft| draft.finish(offset));
            items.extend(finished);
        } else if let Some(draft) = &mut current {
            draft.read_field(&name, params, value);
        }
    }
    items
}

/// The fields of one VEVENT as they are read.
#[derive(Default)]
struct Draft {
    summary: Option<String>,
    start: Option<(String, String)>,
    url: Option<String>,
}

impl Draft {
    /// Keeps the value of one line, when it is a field we show.
    fn read_field(&mut self, name: &str, params: &str, value: &str) {
        match name {
            "SUMMARY" => self.summary = Some(unescape(value)),
            "DTSTART" => {
                self.start = Some((params.to_ascii_uppercase(), value.trim().to_owned()));
            }
            "URL" => self.url = Some(value.trim().to_owned()),
            _ => {}
        }
    }

    /// The item, or None when the event has no readable start.
    fn finish(self, offset: FixedOffset) -> Option<CanvasItem> {
        let (params, value) = self.start?;
        let (at, all_day) = parse_start(&params, &value, offset)?;
        let summary = self.summary.unwrap_or_else(|| "(no title)".to_owned());
        let (title, course) = split_course(&summary);
        Some(CanvasItem {
            title,
            course,
            at,
            all_day,
            url: self.url.filter(|url| url.starts_with("https://")),
        })
    }
}

/// A DTSTART value as an instant and whether it is a date only.
fn parse_start(params: &str, value: &str, offset: FixedOffset) -> Option<(DateTime<Utc>, bool)> {
    let is_date = params.contains("VALUE=DATE") && !params.contains("VALUE=DATE-TIME");
    if is_date || value.len() == DATE_CHARS {
        let day = NaiveDate::parse_from_str(value, "%Y%m%d").ok()?;
        let local = offset
            .from_local_datetime(&day.and_hms_opt(0, 0, 0)?)
            .single()?;
        return Some((local.with_timezone(&Utc), true));
    }
    if let Some(utc) = value.strip_suffix('Z') {
        let naive = NaiveDateTime::parse_from_str(utc, "%Y%m%dT%H%M%S").ok()?;
        return Some((Utc.from_utc_datetime(&naive), false));
    }
    let naive = NaiveDateTime::parse_from_str(value, "%Y%m%dT%H%M%S").ok()?;
    let local = offset.from_local_datetime(&naive).single()?;
    Some((local.with_timezone(&Utc), false))
}

// "Homework 3 [2026Fall-T-CSE310-12345]" -> title and course.
/// The title and the bracketed course code Canvas appends to a summary.
fn split_course(summary: &str) -> (String, Option<String>) {
    let trimmed = summary.trim();
    if let Some(body) = trimmed.strip_suffix(']')
        && let Some(open) = body.rfind('[')
    {
        let title = body[..open].trim();
        let course = body[open + 1..].trim();
        if !title.is_empty() && !course.is_empty() {
            return (title.to_owned(), Some(course.to_owned()));
        }
    }
    (trimmed.to_owned(), None)
}

// ics breaks long lines and starts the next one with a space. glue them back first or half the
// title is gone.
/// Content lines with folded continuations joined back.
fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for raw in text.lines() {
        let raw = raw.trim_end_matches('\r');
        if let Some(rest) = raw.strip_prefix([' ', '\t'])
            && let Some(last) = lines.last_mut()
        {
            last.push_str(rest);
        } else {
            lines.push(raw.to_owned());
        }
    }
    lines
}

/// Text with the iCalendar escapes undone.
fn unescape(value: &str) -> String {
    let mut text = String::with_capacity(value.len());
    let mut chars = value.chars();
    while let Some(character) = chars.next() {
        if character != '\\' {
            text.push(character);
            continue;
        }
        match chars.next() {
            Some('n' | 'N') => text.push(' '),
            Some(other) => text.push(other),
            None => {}
        }
    }
    text.trim().to_owned()
}
