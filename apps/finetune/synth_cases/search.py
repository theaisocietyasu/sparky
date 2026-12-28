"""search: pick the right source, and answer from what came back."""

from __future__ import annotations

from synth_cases.case import HAND_BACK_BANS, Case, build_case

# (id, question, source, words the answer must have)
CATALOG = [
    ("srch-cat-phy121", "Give me a summary of PHY 121 and its credit load.", "course_catalog", ["physics"]),
    ("srch-cat-bio181", "Tell me the course description and credits for BIO 181 at ASU.", "course_catalog", ["biology"]),
    ("srch-cat-chm113", "What is CHM 113 at ASU and what are its prerequisites?", "course_catalog", ["chemistry"]),
    ("srch-cat-eee202", "What are the prerequisites and credits for EEE 202 at ASU?", "course_catalog", ["circuit"]),
    ("srch-cat-mae201", "What does MAE 201 cover at ASU?", "course_catalog", ["mechanics"]),
    ("srch-cat-acc231", "How many credits is ACC 231 at ASU and what does it cover?", "course_catalog", ["accounting"]),
    ("srch-cat-fin300", "What are the prerequisites for FIN 300 at ASU?", "course_catalog", ["finance"]),
    ("srch-cat-ecn211", "What is ECN 211 about at ASU?", "course_catalog", ["macroeconomic"]),
    ("srch-cat-psy101", "Give me the catalog summary and credit hours for PSY 101 at ASU.", "course_catalog", ["psychology"]),
    ("srch-cat-ser222", "What does SER 222 cover at ASU and what are its prerequisites?", "course_catalog", ["data structures"]),
    ("srch-cat-mat266", "What is MAT 266 at ASU and what prerequisite do I need for it?", "course_catalog", ["265"]),
    ("srch-cat-mat267", "What topics does MAT 267 cover at ASU?", "course_catalog", ["calculus"]),
    ("srch-cat-cse310", "Which courses must I finish before taking CSE 310?", "course_catalog", ["data structures"]),
    ("srch-cat-cse340", "What does CSE 340 cover in the ASU course catalog?", "course_catalog", ["programming"]),
    ("srch-cat-cse355", "What is CSE 355 about at ASU?", "course_catalog", ["theoretical"]),
    ("srch-cat-stp226", "Tell me about STP 226 at ASU from the catalog.", "course_catalog", ["statistics"]),
]

# live sources change every minute, so we can check that the right one was asked but not what the
# answer says.
# (id, question, source)
OPEN_SEATS = [
    ("srch-cls-mat265", "Are there open sections of MAT 265 next semester at ASU?", "courses"),
    ("srch-cls-phy121", "Check open seats for PHY 121 at ASU.", "courses"),
    ("srch-cls-chm113", "Does CHM 113 have open seats at ASU?", "courses"),
    ("srch-cls-ecn211", "Are there open seats in ECN 211 at ASU?", "courses"),
    ("srch-cls-psy101", "Check class sections for PSY 101 at ASU.", "courses"),
    ("srch-cls-cse205", "Does CSE 205 have available sections at ASU?", "courses"),
]

# (id, question, source, words the answer must have)
LIBRARY_HOURS = [
    ("srch-lib-noble-mon", "What are Noble Library's hours on Monday?", "library_hours", ["am", "pm"]),
    ("srch-lib-noble-sat", "When is Noble Library open on Saturday?", "library_hours", ["pm"]),
    ("srch-lib-poly-wed", "What are the hours for the Polytechnic campus library on Wednesday?", "library_hours", ["am", "pm"]),
    ("srch-lib-fletcher-tue", "What time does Fletcher Library at West campus open and close on Tuesday?", "library_hours", ["am", "pm"]),
    ("srch-lib-dt-thu", "What are the Downtown Phoenix campus library hours on Thursday?", "library_hours", ["am", "pm"]),
    ("srch-lib-music-wed", "When is the ASU Music Library open on Wednesday?", "library_hours", ["pm"]),
    ("srch-lib-design-mon", "What are the hours for the Design and the Arts Library on Monday?", "library_hours", ["pm"]),
    ("srch-lib-hayden-sun", "What time does Hayden Library open on Sunday?", "library_hours", ["am"]),
]

DINING = [
    ("srch-din-tooker", "What are the dining hours for Tooker House Dining on Tempe campus?", "dining", ["am"]),
    ("srch-din-barrett", "When is Barrett Dining Center open at Tempe?", "dining", ["am"]),
    ("srch-din-manzanita", "What time is Manzanita Dining open on Tempe campus?", "dining", ["am"]),
    ("srch-din-hassayampa", "What are Hassayampa Dining's hours on Tempe campus?", "dining", ["am"]),
    ("srch-din-poly", "What are the dining hall hours at Citrus Dining Pavilion on Polytechnic campus?", "dining", ["am"]),
    ("srch-din-west", "When is Verde Dining Pavilion open at the West Valley campus?", "dining", ["am"]),
    ("srch-din-dtphx", "What are the hours for Taylor Place Dining at Downtown Phoenix campus?", "dining", ["am"]),
    ("srch-din-engrained", "When is Engrained Cafe open at Tempe?", "dining", ["pm"]),
]

CAMPUS_MAP = [
    ("srch-map-coor", "Where is Coor Hall (COOR) on the ASU Tempe campus?", "campus_map", ["coor"]),
    ("srch-map-istb4", "Where is ISTB4 located at ASU?", "campus_map", ["istb"]),
    ("srch-map-ecg", "Where is the Engineering Center G-Wing (ECG) building at ASU?", "campus_map", ["engineering"]),
    ("srch-map-psf", "Where is Physical Sciences F-Wing (PSF) on Tempe campus?", "campus_map", ["physical"]),
    ("srch-map-gwc", "Where is Goldwater Center (GWC) located at ASU Tempe?", "campus_map", ["goldwater"]),
    ("srch-map-bac", "Where is the Business Administration C-Wing (BAC) building at ASU?", "campus_map", ["business"]),
    ("srch-map-sdfc", "Where is the Sun Devil Fitness Complex on Tempe campus?", "campus_map", ["fitness"]),
    ("srch-map-cavc", "Where is the College Avenue Commons (CAVC) building at ASU?", "campus_map", ["college"]),
]

# (id, question, source)
OTHER_LIVE = [
    ("srch-evt-career", "What career or networking events are happening at ASU soon?", "events"),
    ("srch-evt-music", "Are there any music or arts events on the ASU events calendar?", "events"),
    ("srch-evt-tech", "What engineering or technology events are coming up at ASU?", "events"),
    ("srch-shuttle-poly", "When is the next shuttle between Tempe and Polytechnic campus?", "shuttles"),
    ("srch-shuttle-dt", "What is the shuttle status between Tempe and Downtown Phoenix?", "shuttles"),
    ("srch-shuttle-west", "Is the intercampus shuttle running from Tempe out to West Valley right now?", "shuttles"),
    ("srch-rooms-noble", "Are there study rooms available at Noble Library tomorrow?", "study_rooms"),
    ("srch-rooms-hayden", "Check study room availability at Hayden Library tomorrow.", "study_rooms"),
    ("srch-news-asu", "What is the latest ASU campus news?", "news"),
    ("srch-sports-asu", "What are the latest ASU Sun Devils sports updates or schedules?", "sports"),
]

# stored pages answer these, no source needed.
# (id, question, words the answer must have)
STORED = [
    ("srch-stored-poly", "Where is ASU's Polytechnic campus located and what kind of programs is it known for?", ["mesa"]),
    ("srch-stored-west", "Tell me about ASU's West Valley campus and where it's located.", ["glendale"]),
    ("srch-stored-gammage", "Who designed ASU Gammage auditorium?", ["frank lloyd wright"]),
    ("srch-stored-oldmain", "When was Old Main built at ASU and why is it historic?", ["old main"]),
    ("srch-stored-mullett", "What teams play at Mullett Arena at ASU?", ["hockey"]),
    ("srch-stored-biodesign", "What does the Biodesign Institute at ASU focus on?", ["biodesign"]),
    ("srch-stored-thunderbird", "What is the Thunderbird School of Global Management at ASU known for?", ["global"]),
    ("srch-stored-law", "Where is the Sandra Day O'Connor College of Law located?", ["phoenix"]),
    ("srch-stored-crow", "Who is Michael Crow and how long has he been president of ASU?", ["president"]),
    ("srch-stored-rail", "How does Valley Metro Rail connect to ASU campuses?", ["tempe"]),
]

# (id, question, tool, words the answer must have)
WIKIPEDIA_AND_PAPERS = [
    ("tool-wiki-1", "Look up the history of the Hohokam civilization in the Phoenix valley on Wikipedia.", "wikipedia_lookup", ["hohokam"]),
    ("tool-wiki-2", "Use Wikipedia to summarize what the Sonoran Desert is known for.", "wikipedia_lookup", ["sonoran"]),
    ("tool-wiki-3", "Look up Alan Turing's Turing machine concept on Wikipedia.", "wikipedia_lookup", ["turing"]),
    ("tool-paper-1", "Find recent research papers on retrieval augmented generation for large language models.", "search_papers", ["retrieval"]),
    ("tool-paper-2", "Search for academic papers on LoRA low-rank adaptation of language models.", "search_papers", ["lora"]),
    ("tool-paper-3", "Find arXiv papers on flash attention for transformers.", "search_papers", ["attention"]),
]


def build_cases() -> list[Case]:
    cases = [_source_case(*row) for row in CATALOG]
    cases += [_live_case(*row) for row in OPEN_SEATS]
    cases += [_source_case(*row) for row in LIBRARY_HOURS + DINING + CAMPUS_MAP]
    cases += [_live_case(*row) for row in OTHER_LIVE]
    cases += [_tool_case(case_id, question, "search", mentions) for case_id, question, mentions in STORED]
    cases += [_tool_case(*row) for row in WIKIPEDIA_AND_PAPERS]
    return cases


def _source_case(case_id: str, question: str, source: str, mentions: list[str]) -> Case:
    return build_case(
        case_id,
        ["tool_selection", "tool_args", "grounding", "voice"],
        question,
        expect={
            "tool": "search",
            "tool_args_contain": {"source": source},
            "mentions": mentions,
            "not_mentions": HAND_BACK_BANS,
        },
    )


def _live_case(case_id: str, question: str, source: str) -> Case:
    return build_case(
        case_id,
        ["tool_selection", "tool_args", "voice"],
        question,
        expect={
            "tool": "search",
            "tool_args_contain": {"source": source},
            "not_mentions": HAND_BACK_BANS,
        },
    )


def _tool_case(case_id: str, question: str, tool: str, mentions: list[str]) -> Case:
    return build_case(
        case_id,
        ["tool_selection", "grounding", "voice"],
        question,
        expect={"tool": tool, "mentions": mentions, "not_mentions": HAND_BACK_BANS},
    )
