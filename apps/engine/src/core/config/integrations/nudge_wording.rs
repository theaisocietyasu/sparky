//! What the nudges say by default, and the words they look for in a title.

/// Default words in a title that make an assignment big.
pub(super) const BIG_WORK: &[&str] = &[
    "exam",
    "midterm",
    "final",
    "project",
    "paper",
    "essay",
    "report",
    "presentation",
];

/// Default words in a title that make an item an exam.
pub(super) const EXAM_WORDS: &[&str] = &["exam", "midterm", "final", "quiz", "test"];

/// Default lines of the after due check in.
pub(super) const AFTER_DUE_LINES: &[&str] = &[
    "How did {title} go? Whatever happened, it is done now. Want to jot down anything for next time?",
    "{title} is behind you. How do you feel it went?",
    "You made it through {title}. Anything you want to carry into the next one?",
];

/// Default lines of the exam week nudge.
pub(super) const EXAM_WEEK_LINES: &[&str] = &[
    "Exam week: {count} coming up.{list}\nI will keep the other check-ins quiet. Want me to block out study time for each?",
    "Big week ahead, {count} exams:{list}\nI will stay out of your way. Want a study plan, one day at a time?",
    "{count} exams in the next few days:{list}\nWant me to set a reminder to start on the first one?",
];

/// Default lines of the Friday wins.
pub(super) const WINS_LINES: &[&str] = &[
    "Friday check: you got through {count} things this week.{list}\nNice work. Take the evening off.",
    "Week wrapped, {count} done:{list}\nThat is real progress. Enjoy the weekend.",
    "Look at this week: {count} off your plate.{list}\nYou earned a break.",
];

/// Default tips for a student's first weeks.
pub(super) const TIPS: &[&str] = &[
    "Tip: send me a syllabus PDF and I will pull out every due date for you.",
    "Tip: link your Canvas calendar in Settings and I will keep an eye on your deadlines.",
    "Tip: ask me to remind you of anything, like: remind me Sunday at 7 to plan my week.",
    "Tip: tell me what you are into and I will point you to events and clubs that fit.",
    "Tip: tap Thread under any of my messages to dig into it without cluttering this chat.",
];

/// Default instruction for the openings check.
pub(super) const OPPORTUNITY_PROMPT: &str = "Background check, not a question from the student. Search for internships, research positions, hackathons and other openings that are open now and fit what you remember about this student: their major, year, interests and campus. Prefer ASU and Arizona openings and ones with a deadline in the next 30 days. If one clearly fits, write a short friendly message to them, two sentences at most, naming it, the deadline and the link, and why it fits them. You already told them: {already}. Do not repeat those. If nothing clearly fits, answer exactly {nothing}.";

/// Default instruction for the event match.
pub(super) const EVENT_PROMPT: &str = "Background check, not a question from the student. Search ASU events in the next 7 days that fit what you remember about this student: their major, interests, clubs and campus. If one clearly fits, write a short friendly message to them, two sentences at most, naming the event, when and where, with its link, and why it fits them. If nothing clearly fits, or you know too little about them, answer exactly {nothing}.";

/// Default instruction for the academic calendar check.
pub(super) const CALENDAR_PROMPT: &str = "Background check, not a question from the student. Search the ASU academic calendar for dates in the next 14 days that matter to a student: the last day to add or drop, the withdrawal deadline, registration opening, tuition due, financial aid and scholarship deadlines, and days with no classes. Use what you remember about them, such as their year and campus. If one is coming up, write a short friendly message, two sentences at most, with the date and the link. You already told them: {already}. Do not repeat those. If nothing new is coming up, answer exactly {nothing}.";

/// Default instruction for the late study check.
pub(super) const STUDY_PROMPT: &str = "Background check, not a question from the student. They have {item} due {due}. Check ASU library hours tonight and the study rooms. If the main libraries near their campus close before midnight tonight, write a short friendly message, two sentences at most, naming a place that stays open later and its hours, with a link. If they are open late anyway, or you cannot tell, answer exactly {nothing}.";
