"""Questions with something missing: ask back, call no tool."""

from __future__ import annotations

from synth_cases.case import HAND_BACK_BANS, Case, build_case

# which gym? which class? every one of these has more than one right answer.
# (id, question)
AMBIGUOUS = [
    ("clar-gym-hours", "When does the gym close tonight?"),
    ("clar-dining-open", "What time does the dining hall open?"),
    ("clar-lib-open", "Is the library open right now?"),
    ("clar-bookstore", "How late is the bookstore open today?"),
    ("clar-study-room", "Can I book a study room for tomorrow afternoon?"),
    ("clar-shuttle-next", "When does the next shuttle leave?"),
    ("clar-shuttle-time", "How long does the campus shuttle take?"),
    ("clar-drop-deadline", "When is the last day to drop a class?"),
    ("clar-final-exam", "When is my final exam?"),
    ("clar-stats-prereqs", "What are the prerequisites for that statistics class?"),
    ("clar-calc-seats", "Are there open seats in calculus?"),
    ("clar-parking-cost", "How much is a parking pass?"),
    ("clar-advising-where", "Where is my advising office?"),
    ("clar-tutoring-hours", "When is tutoring open?"),
    ("clar-career-fair", "When is the career fair?"),
    ("clar-building-hours", "What time does the building close?"),
    ("clar-coffee-shop", "When does the coffee shop open?"),
    ("clar-rec-center", "Does the rec center have a pool?"),
    ("clar-bus-stop", "Where do I catch the bus?"),
    ("clar-check-schedule", "Could you look up when it opens?"),
    ("clar-campus-housing", "How much do the dorms cost?"),
    ("clar-engineering-advising", "Which advising office do I go to for engineering?"),
    ("clar-lab-room", "Where is the computer lab?"),
    ("clar-printer", "Where can I print something on campus?"),
    ("clar-health-clinic", "What time does the health clinic close?"),
    ("clar-meal-swipe", "Where can I use a meal swipe right now?"),
    ("clar-acronym-sas", "What is SAS at ASU?"),
    ("clar-acronym-css", "Where is the CSS office on campus?"),
    ("clar-transfer-credit", "Will my class transfer to ASU?"),
    ("clar-grad-req", "How many credits do I need for my major?"),
]


def build_cases() -> list[Case]:
    return [_ambiguous_case(*row) for row in AMBIGUOUS]


def _ambiguous_case(case_id: str, question: str) -> Case:
    return build_case(
        case_id,
        ["clarification", "voice"],
        question,
        expect={"clarify": True, "not_mentions": HAND_BACK_BANS},
    )
