//! The configurable wording assembly writes around the prompt sections.

pub mod assemble;
mod blocks;
pub mod capability;
mod fit;

use crate::core::types::agent::assemble::Templates;

/// The configurable wording assembly writes around the sections.
#[derive(Debug, Clone)]
pub struct PromptText {
    /// Line naming the user, with {user} and {roles}.
    pub role_line: String,
    /// Line naming a user who holds no roles, with {user}.
    pub role_line_no_roles: String,
    /// Heading above recalled memories.
    pub memory_header: String,
    /// Heading above what the model may do.
    pub capabilities_header: String,
    /// Heading above the message of ours a reply answers.
    pub reply_header: String,
    /// Line closing a tool result cut to fit the prompt, with {chars}.
    pub result_cut_line: String,
    /// Line naming the current date, with {date}.
    pub date_line: String,
    /// Line added to a call that is offered no tools.
    pub answer_only_line: String,
    /// Line sent back when a tool failed and the sandbox was not tried. Empty turns it off.
    pub sandbox_retry_line: String,
    /// Line naming a file the user attached and its text.
    pub upload_line: String,
    /// Line naming a file no text could be pulled from.
    pub upload_raw_line: String,
    /// Line naming a file read in the engine, for a host with no sandbox.
    pub upload_inline_line: String,
    /// Line naming a file the user attached that could not be opened, with {reason}.
    pub upload_failed_line: String,
    /// What to remember and what never to store, for a private turn with the memory tools.
    pub memory_rules: String,
    /// How to find events and clubs from memories, for a private turn with search.
    pub discovery_rules: String,
    /// How to look ahead for the student, for a private turn.
    pub proactive_rules: String,
    /// How to get to know a new student, for a private turn while few memories describe them.
    pub onboarding_rules: String,
    /// Fact and preference memories at which a student counts as known.
    pub onboarded_at: usize,
    /// How to offer tap-to-answer choices, for a private turn from a client that renders them.
    pub widget_rules: String,
    /// Hours from UTC the date is rendered in.
    pub utc_offset_hours: i32,
}

impl Default for PromptText {
    fn default() -> Self {
        Self::from(&crate::core::config::Prompt::default())
    }
}

impl From<&crate::core::config::Prompt> for PromptText {
    fn from(config: &crate::core::config::Prompt) -> Self {
        Self {
            role_line: config.role_line.clone(),
            role_line_no_roles: config.role_line_no_roles.clone(),
            memory_header: config.memory_header.clone(),
            capabilities_header: config.capabilities_header.clone(),
            reply_header: config.reply_header.clone(),
            result_cut_line: config.result_cut_line.clone(),
            date_line: config.date_line.clone(),
            answer_only_line: config.answer_only_line.clone(),
            sandbox_retry_line: config.sandbox_retry_line.clone(),
            upload_line: config.upload_line.clone(),
            upload_raw_line: config.upload_raw_line.clone(),
            upload_inline_line: config.upload_inline_line.clone(),
            upload_failed_line: config.upload_failed_line.clone(),
            memory_rules: config.memory_rules.clone(),
            discovery_rules: config.discovery_rules.clone(),
            proactive_rules: config.proactive_rules.clone(),
            onboarding_rules: config.onboarding_rules.clone(),
            onboarded_at: config.onboarded_at,
            widget_rules: config.widget_rules.clone(),
            utc_offset_hours: config.utc_offset_hours,
        }
    }
}

impl PromptText {
    // the server runs in utc but the students are in arizona. at 6pm in tempe its already
    // tomorrow in utc, and "whats due today" would be wrong every evening.
    /// Today's date in the configured offset, as the date line renders it.
    pub fn today(&self) -> String {
        const FORMAT: &str = "%A %-d %B %Y";
        let now = chrono::Utc::now();
        let offset = self
            .utc_offset_hours
            .checked_mul(3600)
            .and_then(chrono::FixedOffset::east_opt);
        if let Some(offset) = offset {
            return now.with_timezone(&offset).format(FORMAT).to_string();
        }
        tracing::warn!(
            utc_offset_hours = self.utc_offset_hours,
            "utc offset out of range; the date is rendered in UTC"
        );
        now.format(FORMAT).to_string()
    }

    /// Borrowed view for one assembly pass.
    pub(super) fn templates(&self) -> Templates<'_> {
        Templates {
            role_line: &self.role_line,
            role_line_no_roles: &self.role_line_no_roles,
            memory_header: &self.memory_header,
            capabilities_header: &self.capabilities_header,
            date_line: &self.date_line,
            reply_header: &self.reply_header,
            result_cut_line: &self.result_cut_line,
            memory_rules: &self.memory_rules,
            discovery_rules: &self.discovery_rules,
            proactive_rules: &self.proactive_rules,
            onboarding_rules: &self.onboarding_rules,
            onboarded_at: self.onboarded_at,
            widget_rules: &self.widget_rules,
        }
    }
}
