"""read_page: open the page the student names, or the one a thin search leads to."""

from __future__ import annotations

from synth_cases.case import HAND_BACK_BANS, Case, build_case

# (id, question, words the answer must have)
LINKS = [
    ("rp-url-calendar", "Read https://students.asu.edu/academic-calendar and tell me what sessions ASU offers in a typical semester.", ["session"]),
    ("rp-url-parking", "Check https://cfo.asu.edu/parking and summarize the main parking options for students.", ["parking"]),
    ("rp-url-housing", "Open https://housing.asu.edu/ and tell me what housing options ASU offers.", ["housing"]),
    ("rp-url-tuition", "Read https://tuition.asu.edu/ and explain what tools or info it provides for estimating costs.", ["tuition"]),
    ("rp-url-health", "Look at https://eoss.asu.edu/health and tell me what services ASU Health Services provides.", ["health"]),
    ("rp-url-counseling", "Check https://eoss.asu.edu/counseling and tell me how ASU Counseling Services supports students.", ["counseling"]),
    ("rp-url-career", "Read https://career.asu.edu/ and tell me what career resources are listed there.", ["career"]),
    ("rp-url-sails", "Open https://eoss.asu.edu/accessibility and summarize what SAILS does for ASU students.", ["accessibility"]),
    ("rp-url-fulton", "Read https://engineering.asu.edu/ and tell me about the Fulton Schools of Engineering.", ["engineering"]),
    ("rp-url-wpcarey", "Check https://wpcarey.asu.edu/ and tell me what degree programs or focus areas it highlights.", ["business"]),
    ("rp-url-barrett", "Open https://barretthonors.asu.edu/ and summarize what Barrett, The Honors College offers.", ["honors"]),
    ("rp-url-cronkite", "Read https://cronkite.asu.edu/ and tell me what the Cronkite School focuses on.", ["journalism"]),
    ("rp-url-herberger", "Check https://herbergerinstitute.asu.edu/ and summarize what disciplines it covers.", ["design"]),
    ("rp-url-registrar", "Open https://registrar.asu.edu/ and tell me what student services the University Registrar handles.", ["registrar"]),
    ("rp-url-finaid", "Read https://tuition.asu.edu/financial-aid and summarize the main types of financial aid mentioned.", ["aid"]),
    ("rp-url-lib", "Check https://lib.asu.edu/ and tell me what resources ASU Library offers students.", ["library"]),
    ("rp-url-tutoring", "Read https://tutoring.asu.edu/ and tell me what tutoring services are available.", ["tutoring"]),
    ("rp-url-graduation", "Open https://graduation.asu.edu/ and tell me what steps students take for graduation.", ["graduation"]),
    ("rp-url-orientation", "Check https://orientation.asu.edu/ and tell me what new student orientation covers.", ["orientation"]),
    ("rp-url-studyabroad", "Read https://mystudyabroad.asu.edu/ and summarize what ASU Study Abroad offers.", ["abroad"]),
    ("rp-url-transit", "Open https://cfo.asu.edu/transit and tell me what transit options ASU highlights for students.", ["transit"]),
    ("rp-url-fitness", "Read https://fitness.asu.edu/ and tell me what Sun Devil Fitness offers.", ["fitness"]),
    ("rp-url-issc", "Check https://issc.asu.edu/ and summarize what the International Students and Scholars Center does.", ["international"]),
    ("rp-url-veterans", "Open https://veterans.asu.edu/ and tell me what the Pat Tillman Veterans Center provides.", ["veteran"]),
    ("rp-url-online", "Read https://asuonline.asu.edu/ and tell me how ASU Online works.", ["online"]),
]

# here the student gives no link. a search only finds a thin snippet, so the model has to go and
# read the page itself.
# (id, question)
THIN_SEARCHES = [
    ("rp-thin-scholarships-nursing", "What scholarships are available for undergraduate nursing students at ASU?"),
    ("rp-thin-scholarships-transfer", "What ASU scholarships can an incoming transfer student apply for?"),
    ("rp-thin-scholarships-engineering", "Which scholarships can a mechanical engineering sophomore at ASU apply for?"),
    ("rp-thin-scholarships-business", "What merit or need scholarships does ASU list for W. P. Carey business undergraduates?"),
    ("rp-thin-scholarships-grad", "What fellowships or scholarships does ASU list for graduate students?"),
    ("rp-thin-scholarships-intl", "Are there ASU scholarships listed for international undergraduate students?"),
    ("rp-thin-scholarships-firstgen", "What scholarships does ASU have for first-generation college students?"),
    ("rp-thin-scholarships-journalism", "What scholarships can a journalism student in Cronkite apply for at ASU?"),
    ("rp-thin-scholarships-sustainability", "Which scholarships at ASU are for sustainability majors?"),
    ("rp-thin-scholarships-barrett", "What special scholarships are available to Barrett Honors students at ASU?"),
    ("rp-thin-academic-integrity", "Where can I find ASU's academic integrity policy details and what does it cover?"),
    ("rp-thin-grade-replacement", "How does ASU's undergraduate repeat-for-credit or grade replacement policy work?"),
    ("rp-thin-medical-withdrawal", "What is the process for a medical or compassionate withdrawal at ASU?"),
    ("rp-thin-residency-tuition", "What are the main requirements to qualify for Arizona in-state residency for tuition at ASU?"),
    ("rp-thin-deans-list", "What GPA and credit hours do you need to make the Dean's List at ASU?"),
    ("rp-thin-sun-card", "How do I get a replacement Sun Card at ASU and what does it cost?"),
    ("rp-thin-immunization", "What immunizations are required for incoming ASU students?"),
    ("rp-thin-bicycle-reg", "Does ASU require students to register their bikes on campus, and how does bike valet work?"),
    ("rp-thin-writing-center", "How do ASU Writing Centers appointments work for undergrads?"),
    ("rp-thin-emergency-loan", "Does ASU offer short-term emergency loans or student crisis funds?"),
]


def build_cases() -> list[Case]:
    cases = [_link_case(*row) for row in LINKS]
    cases += [_thin_search_case(*row) for row in THIN_SEARCHES]
    return cases


def _link_case(case_id: str, question: str, mentions: list[str]) -> Case:
    return build_case(
        case_id,
        ["tool_selection", "tool_args", "grounding", "voice"],
        question,
        expect={
            "tool": "read_page",
            "tool_args_contain": {"url": "asu.edu"},
            "mentions": mentions,
            "not_mentions": HAND_BACK_BANS,
        },
    )


def _thin_search_case(case_id: str, question: str) -> Case:
    return build_case(
        case_id,
        ["tool_selection", "voice"],
        question,
        expect={"tool": "read_page", "not_mentions": HAND_BACK_BANS},
    )
