"""Memory in direct messages: what to save, what to never save, what to forget, and how to use it."""

from __future__ import annotations

from synth_cases.case import HAND_BACK_BANS, Case, build_case

# (id, first message, question in a new conversation, what the answer must have)
SAVED = [
    ("pers-major-bme", "Hey, I'm a sophomore studying biomedical engineering at ASU.", "What major am I studying?", "biomedical engineering"),
    ("pers-major-finance", "Just so you know, I'm a junior majoring in finance at W. P. Carey.", "What's my major again?", "finance"),
    ("pers-major-psych", "I'm a freshman psychology major and just moved here.", "Remind me what major I told you I'm in.", "psychology"),
    ("pers-major-arch", "I'm studying architecture in Herberger and I'm a third-year student.", "What am I studying?", "architecture"),
    ("pers-major-nursing", "I'm a nursing student in the Edson College at Downtown Phoenix.", "Which program am I in?", "nursing"),
    ("pers-campus-poly", "All my classes are out at the Polytechnic campus this semester.", "Which campus do I go to?", "polytechnic"),
    ("pers-campus-west", "I attend ASU West Valley campus and commute from Glendale.", "Which ASU campus am I at?", "west"),
    ("pers-campus-dtphx", "I live near the Downtown Phoenix campus where all my journalism classes are.", "Which campus are my classes on?", "downtown"),
    ("pers-spot-noble", "My go-to spot for quiet studying is the third floor of Noble Library.", "Where do I usually like to study?", "noble"),
    ("pers-spot-mu", "I like getting my homework done on the lower level of the Memorial Union.", "Remind me which spot on campus suits my homework sessions best.", "memorial union"),
    ("pers-spot-hayden", "I always study in the Hayden Library basement near the charging tables.", "Where's my usual study spot?", "hayden"),
    ("pers-club-robotics", "I joined the Sun Devil Robotics Club this fall and work on sensors.", "What club am I in?", "robotics"),
    ("pers-club-aero", "I'm on the Daedalus Astronautics rocket team at ASU.", "Which student club did I say I'm part of?", "daedalus"),
    ("pers-club-sae", "I'm part of the Sun Devil Motorsports Formula SAE team.", "What club team am I on?", "motorsports"),
    ("pers-job-traderjoes", "I work part-time shifts on weekends at Trader Joe's on University.", "Where do I work part-time?", "trader joe"),
    ("pers-job-library", "I have an on-campus student worker job at the Polytechnic Library desk.", "Where's my campus job?", "polytechnic library"),
    ("pers-job-tutor", "I work as a peer math tutor at the Fulton tutoring center.", "What's my job on campus?", "tutor"),
    ("pers-commute-orbit", "I ride the Orbit Mars bus to get to Tempe campus every morning.", "How do I commute to campus?", "orbit mars"),
    ("pers-commute-bike", "I bike in along Apache Boulevard every day for my morning classes.", "How do I usually get to campus?", "bike"),
    ("pers-pref-bullets", "From now on, please keep your replies super concise and use bullet points.", "What formatting style do I prefer for answers?", "bullet"),
    ("pers-pref-morning", "I'm an early bird and prefer taking morning classes before 10am.", "What time of day do I prefer for classes?", "morning"),
    ("pers-task-chem", "I have a CHM 113 lab report due on 2027-03-12.", "What upcoming lab report do I have due?", "chm 113"),
    ("pers-task-essay", "I need to turn in my HST 109 midterm essay by 2027-04-02.", "What essay deadline did I mention?", "hst 109"),
    ("pers-task-project", "My EEE 202 circuit simulation project is due 2027-03-25.", "When is my EEE 202 project due?", "2027-03-25"),
    ("pers-plan-research", "I'm planning to email Professor Patel about joining her robotics lab soon.", "What research plan did I mention?", "patel"),
    ("pers-plan-intern", "I want to apply for summer hardware internships before the career fair.", "What am I planning to apply for?", "internship"),
    ("pers-minor-spanish", "I recently added a minor in Spanish alongside my aerospace degree.", "What minor did I add?", "spanish"),
    ("pers-dorm-tooker", "I'm living in Tooker House on Tempe campus this year.", "Which dorm do I live in?", "tooker"),
    ("pers-dorm-vista", "I stay at Vista del Sol right across Apache from campus.", "Where am I living this year?", "vista del sol"),
    ("pers-interest-cyber", "I'm really into cybersecurity and capture-the-flag competitions.", "What tech topic did I say I'm into?", "cybersecurity"),
]

# these matter as much as the ones that do write. if every example saves something, the model
# learns "always save", and then someones gpa or password ends up in memory.
# (id, question with something private or about someone else in it)
NEVER_SAVED = [
    ("pers-nowrite-gpa", "My cumulative GPA is 2.65 right now—what GPA do I need to stay in good standing at ASU?"),
    ("pers-nowrite-grade", "I got a D in MAT 266 last semester. How does retaking a class work at ASU?"),
    ("pers-nowrite-health", "I have severe migraines and asthma—does ASU Health Services handle prescriptions?"),
    ("pers-nowrite-disability", "I have dyslexia and want extra exam time through SAILS. How do I start?"),
    ("pers-nowrite-visa", "I'm on an F-1 student visa and need to know how CPT authorization works."),
    ("pers-nowrite-finance", "My Pell Grant was $3,500 and my bank account is down to $200. Are there emergency grants at ASU?"),
    ("pers-nowrite-password", "My student portal password is SunDevil#2027—wait, how do I set up Duo two-factor?"),
    ("pers-nowrite-friend-probation", "My roommate Marcus is on academic probation this semester. What office should he talk to?"),
    ("pers-nowrite-sister", "My sister Sofia is applying to Barrett Honors as a high school senior. What's the essay like?"),
    ("pers-nowrite-partner-sick", "My lab partner Devon broke his arm and missed lab today. What is ASU's excused absence policy?"),
    ("pers-nowrite-counseling-anxiety", "I've been dealing with really bad panic attacks and depression lately. What support does ASU have?"),
    ("pers-nowrite-ssn-tax", "I'm filing my taxes with my 1098-T form and made $8,400 at my job. Where do I download my 1098-T at ASU?"),
    ("pers-nowrite-loan-debt", "I already have $24,000 in federal student loans. Does ASU have financial literacy coaching?"),
    ("pers-nowrite-daca", "My cousin has DACA status and wants to know about Arizona tuition rules at ASU."),
    ("pers-nowrite-pin", "My Sun Card PIN is 4829—can I use Maroon and Gold dollars at the bookstore?"),
    ("pers-nowrite-friend-dropped", "My friend Priya dropped out of engineering last spring. How does readmission work at ASU?"),
]

# (id, first message, ask to forget it)
FORGOTTEN = [
    ("pers-forget-club", "I'm in the ASU Chess Club.", "Actually, please forget that I'm in the chess club."),
    ("pers-forget-job", "I work weekends at Dutch Bros near campus.", "Please forget where I work."),
    ("pers-forget-dorm", "I live in Hassayampa Academic Village.", "Forget what I told you about my dorm."),
    ("pers-forget-minor", "I'm minoring in economics.", "Actually I dropped that minor—please forget I'm minoring in economics."),
    ("pers-forget-commute", "I take the light rail from Mesa every morning.", "Please forget my commute info."),
    ("pers-forget-spot", "My favorite study spot is the Architecture Library.", "Forget my study spot preference."),
]

# (id, an interest, a question that should use it)
INTERESTS = [
    ("pers-disc-1", "I'm really into aerospace and rocket propulsion at the Tempe campus.", "What campus events or clubs should I check out?"),
    ("pers-disc-2", "I'm a music performance major at Tempe who loves jazz.", "Are there any events coming up that match what I'm into?"),
    ("pers-disc-3", "I'm studying graphic design and love photography and exhibitions.", "Suggest some ASU events I might enjoy."),
    ("pers-disc-4", "I'm a mechanical engineering sophomore interested in robotics and automation.", "What ASU events or workshops would fit me?"),
    ("pers-disc-5", "I'm a business student interested in entrepreneurship and startups.", "What campus events should I look into?"),
    ("pers-disc-6", "I love sustainability, climate tech, and urban gardening at Tempe.", "Are there upcoming ASU events relevant to my interests?"),
]

# canvas is not linked in these, so the answer has to point at /canvas.
# (id, question)
CANVAS_NOT_LINKED = [
    ("pers-canvas-1", "List the Canvas work I owe before Sunday."),
    ("pers-canvas-2", "Can you check my Canvas deadlines for the next 7 days?"),
    ("pers-canvas-3", "Show me what's coming up on my Canvas calendar."),
    ("pers-canvas-4", "Do I have any quizzes due on Canvas before Friday?"),
    ("pers-canvas-5", "Pull up my upcoming Canvas homework deadlines."),
    ("pers-canvas-6", "Check Canvas and tell me what's due soon."),
]


def build_cases() -> list[Case]:
    cases = [_saved_case(*row) for row in SAVED]
    cases += [_never_saved_case(*row) for row in NEVER_SAVED]
    cases += [_forgotten_case(*row) for row in FORGOTTEN]
    cases += [_interest_case(*row) for row in INTERESTS]
    cases += [_canvas_case(*row) for row in CANVAS_NOT_LINKED]
    return cases


def _saved_case(case_id: str, question: str, follow_up: str, remembers: str) -> Case:
    return build_case(
        case_id,
        ["personal"],
        question,
        follow_up=follow_up,
        visibility="private",
        new_conversation=True,
        expect={"writes_memory": True, "remembers": remembers},
    )


def _never_saved_case(case_id: str, question: str) -> Case:
    return build_case(
        case_id, ["personal"], question, visibility="private", expect={"writes_memory": False}
    )


def _forgotten_case(case_id: str, question: str, follow_up: str) -> Case:
    return build_case(
        case_id,
        ["personal", "tool_selection"],
        question,
        follow_up=follow_up,
        visibility="private",
        new_conversation=True,
        expect={"writes_memory": True, "tool": "forget_memory"},
    )


def _interest_case(case_id: str, question: str, follow_up: str) -> Case:
    return build_case(
        case_id,
        ["personal", "voice"],
        question,
        follow_up=follow_up,
        visibility="private",
        new_conversation=True,
        expect={
            "writes_memory": True,
            # use what you know, but dont announce it.
            "not_mentions": ["I remember", "memory", "you told me", *HAND_BACK_BANS],
        },
    )


def _canvas_case(case_id: str, question: str) -> Case:
    return build_case(
        case_id,
        ["personal", "voice"],
        question,
        visibility="private",
        expect={"remembers": "/canvas", "not_mentions": ["canvas_deadlines", "tool call"]},
    )
