//! What may be remembered: the checks remember makes before it writes.

use chrono::{FixedOffset, NaiveDate, Utc};
use serde::Deserialize;

use crate::core::config::MemorySettings;
use crate::core::types::memory::{MemoryKind, NewMemory};

/// Arguments of remember.
#[derive(Debug, Deserialize)]
pub struct RememberArgs {
    /// Kind of memory.
    pub kind: MemoryKind,
    /// The line to keep.
    pub text: String,
    /// Due date of a task.
    #[serde(default)]
    pub due: Option<String>,
    /// Seal it at rest.
    #[serde(default)]
    pub sensitive: bool,
}

/// What remember checks before it writes.
#[derive(Debug, Clone)]
pub struct MemoryRules {
    /// Longest memory, in characters.
    pub max_chars: usize,
    /// Lowercase fragments that make remember refuse the text.
    pub refuse_terms: Vec<String>,
    /// Lowercase fragments that make remember seal the text.
    pub sensitive_terms: Vec<String>,
    /// The clock a due date is read by.
    pub offset: FixedOffset,
}

impl MemoryRules {
    /// The rules from the memory section and the clock of the students.
    pub fn new(config: &MemorySettings, offset: FixedOffset) -> Self {
        let lower = |terms: &[String]| terms.iter().map(|term| term.to_lowercase()).collect();
        Self {
            max_chars: config.max_chars,
            refuse_terms: lower(&config.refuse_terms),
            sensitive_terms: lower(&config.sensitive_terms),
            offset,
        }
    }

    /// The memory to write, or why it is refused.
    pub fn check(&self, args: &RememberArgs) -> Result<NewMemory, String> {
        let text = args.text.trim().to_owned();
        if text.is_empty() {
            return Err("the text is empty".into());
        }
        if text.chars().count() > self.max_chars {
            return Err(format!(
                "the text is longer than {} characters; keep one short line",
                self.max_chars
            ));
        }
        let lower = text.to_lowercase();
        if let Some(term) = find_term(&lower, &self.refuse_terms) {
            return Err(format!("text about {term} is never stored"));
        }
        // two ways to be sensitive: the model says so, or one of our words is in there. sensitive
        // ones get encrypted in the db.
        let sensitive = args.sensitive || find_term(&lower, &self.sensitive_terms).is_some();
        Ok(NewMemory {
            kind: args.kind,
            due: self.due_date(args)?,
            text,
            sensitive,
        })
    }

    /// The day a task is due. None for anything else, and for a task the student only plans.
    fn due_date(&self, args: &RememberArgs) -> Result<Option<NaiveDate>, String> {
        let day = args.due.as_deref().unwrap_or_default().trim();
        // A task with no date is a plan the student mentioned; it gets a follow up.
        if args.kind != MemoryKind::Task || day.is_empty() {
            return Ok(None);
        }
        let due = NaiveDate::parse_from_str(day, "%Y-%m-%d")
            .map_err(|_| format!("due {day} is not a YYYY-MM-DD date"))?;
        let today = Utc::now().with_timezone(&self.offset).date_naive();
        if due < today {
            return Err(format!("due {day} has passed"));
        }
        Ok(Some(due))
    }
}

/// The first of the terms that lowercase text contains.
fn find_term<'a>(lower: &str, terms: &'a [String]) -> Option<&'a String> {
    terms.iter().find(|term| lower.contains(term.as_str()))
}
