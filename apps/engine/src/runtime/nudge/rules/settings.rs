//! The settings the rules use.

/// The settings the rules use.
#[derive(Debug, Clone)]
pub struct Rules {
    /// Local hour the weekday brief goes out from.
    pub brief_hour: u32,
    /// Days ahead the brief and the plan cover.
    pub brief_days: i64,
    /// Local hour the Sunday plan goes out from.
    pub week_plan_hour: u32,
    /// Hours before a deadline the due soon nudge goes out.
    pub due_soon_hours: i64,
    /// Days before a big assignment the start early nudge goes out.
    pub start_early_days: i64,
    /// Lowercase words that make an assignment big.
    pub big_work: Vec<String>,
    /// Days ahead a new assignment is looked for.
    pub new_item_days: i64,
    /// Days after a plan is saved that the follow up goes out.
    pub follow_up_days: i64,
    /// A plan older than this gets no follow up.
    pub follow_up_max_days: i64,
    /// Hours after a big item was due that the check in may still go out.
    pub after_due_hours: i64,
    /// Lines of the after due check in, one picked per item. {title} is replaced.
    pub after_due_lines: Vec<String>,
    /// Lowercase words that make an item an exam.
    pub exam_words: Vec<String>,
    /// Exams in the next 7 days that make an exam week.
    pub exam_week_min: usize,
    /// Lines of the exam week nudge. {count} and {list} are replaced.
    pub exam_week_lines: Vec<String>,
    /// Local hour the Friday wins go out from.
    pub wins_hour: u32,
    /// Items done this week that make wins worth sending.
    pub wins_min: usize,
    /// Lines of the Friday wins. {count} and {list} are replaced.
    pub wins_lines: Vec<String>,
    /// Days after the first chat that tips go out.
    pub tips_days: i64,
    /// Local hour tips go out from.
    pub tip_hour: u32,
    /// The tips, in order, each sent once.
    pub tips: Vec<String>,
}

impl Default for Rules {
    fn default() -> Self {
        let lines = |all: &[&str]| all.iter().map(|line| (*line).to_owned()).collect();
        Self {
            brief_hour: 8,
            brief_days: 7,
            week_plan_hour: 18,
            due_soon_hours: 24,
            start_early_days: 3,
            big_work: lines(&["exam", "midterm", "final", "project", "paper", "essay"]),
            new_item_days: 21,
            follow_up_days: 3,
            follow_up_max_days: 10,
            after_due_hours: 8,
            after_due_lines: lines(&["How did {title} go?"]),
            exam_words: lines(&["exam", "midterm", "final", "quiz", "test"]),
            exam_week_min: 2,
            exam_week_lines: lines(&["Exam week: {count} coming up.{list}"]),
            wins_hour: 15,
            wins_min: 2,
            wins_lines: lines(&["You got through {count} things this week.{list}"]),
            tips_days: 14,
            tip_hour: 11,
            tips: Vec::new(),
        }
    }
}
