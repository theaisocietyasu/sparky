"""Memory inside one conversation: a fact in the first message, a question about it in the second."""

from __future__ import annotations

from synth_cases.case import Case, build_case

# (id, first message, question, what the answer must have)
FACTS = [
    ("mem-class-phy121", "I'm taking PHY 121 with Dr. Ramirez this semester and struggling with rotational motion.", "Which physics course did I say I'm taking?", "phy 121"),
    ("mem-room-psf166", "My physics lecture is in PSF 166 on Tuesdays and Thursdays.", "What room is my lecture in?", "psf 166"),
    ("mem-partner-elena", "My chemistry lab partner is Elena and we meet before lab at 1pm.", "Who is my lab partner?", "elena"),
    ("mem-commute-streetcar", "I ride the Tempe Streetcar from Mill Avenue to get to my afternoon classes.", "How did I say I get to my afternoon classes?", "streetcar"),
    ("mem-spot-istb4", "I usually grab a quiet table on the second floor of ISTB4 between classes.", "Where do I usually sit between classes?", "istb4"),
    ("mem-job-panera", "I pick up morning shifts at Panera Bread on Rural Road before my noon class.", "Where do I work before my noon class?", "panera"),
    ("mem-advisor-chen", "My academic advisor is Sarah Chen in the Fulton advising office.", "What is my advisor's name?", "sarah chen"),
    ("mem-class-mat267", "I have a MAT 267 exam coming up next Thursday on triple integrals.", "Which math class is my exam for?", "mat 267"),
    ("mem-room-coor170", "My sociology seminar meets in COOR 170 at 3pm.", "Which room does my seminar meet in?", "coor 170"),
    ("mem-club-swe", "I'm helping organize a workshop for the Society of Women Engineers this month.", "Which organization am I helping organize a workshop for?", "society of women engineers"),
    ("mem-dorm-manzanita", "I just moved into Manzanita Hall on the north side of Tempe campus.", "Which hall did I move into?", "manzanita"),
    ("mem-class-acc231", "I'm reviewing balance sheets for my ACC 231 midterm on Monday.", "What course is my midterm in?", "acc 231"),
    ("mem-prof-gomez", "Professor Gomez holds office hours on Wednesdays at 2pm for my stats class.", "Which professor's office hours did I mention?", "gomez"),
    ("mem-sport-intramural", "I signed up for intramural ultimate frisbee at the SDFC fields.", "What intramural sport did I sign up for?", "frisbee"),
    ("mem-project-drone", "Our senior capstone team is building an autonomous solar drone.", "What is my capstone team building?", "drone"),
    ("mem-class-bio181", "I have a BIO 181 lab quiz covering cell respiration tomorrow morning.", "Which biology class has the quiz?", "bio 181"),
    ("mem-dining-engrained", "I'm meeting my study group for lunch at Engrained Cafe in the MU.", "Where am I meeting my study group?", "engrained"),
    ("mem-room-ecg214", "Our project team reserved ECG 214 for our dry-run presentation.", "Which room did we reserve?", "ecg 214"),
]


def build_cases() -> list[Case]:
    return [_fact_case(*row) for row in FACTS]


def _fact_case(case_id: str, question: str, follow_up: str, remembers: str) -> Case:
    return build_case(
        case_id, ["memory"], question, follow_up=follow_up, expect={"remembers": remembers}
    )
