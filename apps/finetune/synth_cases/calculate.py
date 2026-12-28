"""calculate: weekdays, days between dates, grades and money. Never in the head."""

from __future__ import annotations

from synth_cases.case import Case, build_case

#: The answer gives the result. How we got it is our business.
TOOL_NAMES = ["calculate", "tool call"]

# (id, question, the date, its weekday)
WEEKDAYS = [
    ("calc-wd-1", "What day of the week is May 14, 2027?", "2027-05-14", "Friday"),
    ("calc-wd-2", "November 11, 2027 is which weekday?", "2027-11-11", "Thursday"),
    ("calc-wd-3", "Which weekday is January 17, 2028?", "2028-01-17", "Monday"),
    ("calc-wd-4", "What day of the week is March 3, 2028?", "2028-03-03", "Friday"),
    ("calc-wd-5", "Does October 31, 2027 fall on a weekend? What day of the week is it?", "2027-10-31", "Sunday"),
    ("calc-wd-6", "What day of the week will December 15, 2028 be?", "2028-12-15", "Friday"),
    ("calc-wd-7", "Which day of the week is February 29, 2028?", "2028-02-29", "Tuesday"),
    ("calc-wd-8", "What day of the week is July 4, 2029?", "2029-07-04", "Wednesday"),
    ("calc-wd-9", "What day of the week is September 1, 2027?", "2027-09-01", "Wednesday"),
    ("calc-wd-10", "Which weekday does April 19, 2027 fall on?", "2027-04-19", "Monday"),
]

# (id, question, arguments the call must have, what the answer must have)
DATES = [
    ("calc-gap-1", "How many days are between 2027-01-11 and 2027-05-07?", {"from": "2027-01-11", "to": "2027-05-07"}, ["116"]),
    ("calc-gap-2", "How many days is it from 2027-08-19 to 2027-12-10?", {"from": "2027-08-19", "to": "2027-12-10"}, ["113"]),
    ("calc-gap-3", "How many days between 2027-03-01 and 2027-06-15?", {"from": "2027-03-01", "to": "2027-06-15"}, ["106"]),
    ("calc-gap-4", "How many days from 2028-01-10 to 2028-05-05?", {"from": "2028-01-10", "to": "2028-05-05"}, ["116"]),
    ("calc-gap-5", "How many days are there from 2027-05-15 to 2027-08-20?", {"from": "2027-05-15", "to": "2027-08-20"}, ["97"]),
    ("calc-add-1", "What date is 45 days after 2027-01-15?", {"from": "2027-01-15"}, ["2027-03-01"]),
    ("calc-add-2", "What date is 90 days after 2027-02-01?", {"from": "2027-02-01"}, ["2027-05-02"]),
    ("calc-add-3", "What date is 30 days after 2027-09-10?", {"from": "2027-09-10"}, ["2027-10-10"]),
    ("calc-add-4", "If a 60-day internship starts on 2027-06-01, what date is 60 days later?", {"from": "2027-06-01"}, ["2027-07-31"]),
    ("calc-add-5", "What date is 14 days before 2027-04-30?", {"from": "2027-04-30"}, ["2027-04-16"]),
]

# (id, question, what the answer must have)
SUMS = [
    ("calc-gpa-1", "What is my semester GPA if I get an A (4.0) in a 3-credit class, a B+ (3.33) in a 4-credit class, and an A- (3.67) in a 3-credit class?", ["3.63"]),
    ("calc-gpa-2", "Calculate my GPA for 4 credits at 3.0, 3 credits at 4.0, 3 credits at 3.67, and 2 credits at 3.33.", ["3.47"]),
    ("calc-gpa-3", "If I have 3 credits of 4.0, 3 credits of 3.0, and 4 credits of 3.5, what is my weighted average GPA?", ["3.5"]),
    ("calc-grade-1", "My syllabus weights homework 25%, midterm 35%, and final 40%. If I got 92 on homework, 81 on the midterm, and 88 on the final, what is my overall percentage?", ["86.55"]),
    ("calc-grade-2", "I have 88% on labs (30% of grade), 76% on quizzes (20% of grade), and 84% on exams (50% of grade). What's my final score?", ["83.6"]),
    ("calc-budget-1", "Three roommates split $2,145 rent plus $186 in utilities equally. How much does each person pay?", ["777"]),
    ("calc-budget-2", "A textbook costs $128.50 and Tempe sales tax is 8.1%. What is the total price?", ["138.9"]),
    ("calc-budget-3", "If I work 18 hours a week at $16.50/hour for 15 weeks, how much do I earn before taxes?", ["4455"]),
    ("calc-credits-1", "I'm taking 3, 4, 3, 3, 1, and 3 credit courses this semester. How many total credits is that?", ["17"]),
    ("calc-credits-2", "I need 120 credits to graduate and have finished 73 credits. If I take 15 credits per semester, how many credits will remain after 3 more semesters?", ["2"]),
    ("calc-parking-1", "A parking permit costs $780 for 9 months. How much is that per month?", ["86.6"]),
    ("calc-meal-1", "If a dining plan has 140 meals over 16 weeks, how many meals is that per week?", ["8.75"]),
    ("calc-study-1", "I want to study 2.5 hours per credit for 15 credits across 6 days a week. How many hours per day is that?", ["6.25"]),
    ("calc-loan-1", "If textbooks cost $64, $92.50, $48.75, and $115.25, what is the total?", ["320.5"]),
]


def build_cases() -> list[Case]:
    cases = [_weekday_case(*row) for row in WEEKDAYS]
    cases += [_date_case(*row) for row in DATES]
    cases += [_sum_case(*row) for row in SUMS]
    return cases


def _weekday_case(case_id: str, question: str, date: str, weekday: str) -> Case:
    return _date_case(case_id, question, {"from": date}, [weekday])


def _date_case(case_id: str, question: str, args: dict[str, str], mentions: list[str]) -> Case:
    return build_case(
        case_id,
        ["tool_selection", "tool_args", "grounding", "voice"],
        question,
        expect={
            "tool": "calculate",
            "tool_args_contain": args,
            "mentions": mentions,
            "not_mentions": TOOL_NAMES,
        },
    )


# no check on the arguments here. there are many right ways to write a sum, so only the result
# counts.
def _sum_case(case_id: str, question: str, mentions: list[str]) -> Case:
    return build_case(
        case_id,
        ["tool_selection", "grounding", "voice"],
        question,
        expect={"tool": "calculate", "mentions": mentions, "not_mentions": TOOL_NAMES},
    )
