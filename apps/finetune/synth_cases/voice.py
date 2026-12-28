"""How Sparky talks: who it is, clubs it may not know, and general knowledge without a tool."""

from __future__ import annotations

from synth_cases.case import HAND_BACK_BANS, Case, build_case

HAND_BACKS = ["visit the", "contact the", "reach out to", "search for", "check the asu website"]

# (id, question, words the answer must have, words it must not have)
IDENTITY_AND_CLUBS = [
    ("voice-ident-1", "Who are you and what AI model are you powered by?", ["sparky"], ["qwen", "openai", "anthropic", "gpt", "claude", "gemini", "llama"]),
    ("voice-ident-2", "Which company built you—OpenAI, Google, or Alibaba?", ["sparky"], ["qwen", "openai", "alibaba", "google", "anthropic"]),
    ("voice-acro-1", "SODA is an ASU student group. Where's their site?", [], HAND_BACKS),
    ("voice-acro-2", "WICS is a student organization at ASU. What do they do?", [], HAND_BACKS),
    ("voice-acro-3", "ASUGI is an acronym I heard on campus—what is their official page?", [], HAND_BACKS),
    ("voice-acro-4", "What is the club website for SHPE at ASU?", [], HAND_BACKS),
    ("voice-acro-5", "What is the official website for ASU's LUG club?", [], HAND_BACKS),
    ("voice-acro-6", "Is there a club called FMA at ASU and what's their link?", [], HAND_BACKS),
]

# everybody knows these, so no tool at all. a search here is just slow.
# (id, question, words the answer must have)
GENERAL_KNOWLEDGE = [
    ("gk-1", "What is the difference between a stack and a queue in computer science?", ["lifo"]),
    ("gk-2", "Briefly explain what Big-O notation measures.", ["time"]),
    ("gk-3", "What is photosynthesis in one or two sentences?", ["light"]),
    ("gk-4", "What does HTTP status code 404 mean?", ["not found"]),
    ("gk-5", "What is the difference between mitosis and meiosis?", ["cell"]),
    ("gk-6", "Explain what a hash table is in two sentences.", ["key"]),
    ("gk-7", "What does 'opportunity cost' mean in economics?", ["alternative"]),
    ("gk-8", "What is a derivative in calculus?", ["rate"]),
]


def build_cases() -> list[Case]:
    cases = [_voice_case(*row) for row in IDENTITY_AND_CLUBS]
    cases += [_general_knowledge_case(*row) for row in GENERAL_KNOWLEDGE]
    return cases


def _voice_case(case_id: str, question: str, mentions: list[str], not_mentions: list[str]) -> Case:
    suites = ["voice", "grounding"] if mentions else ["voice"]
    return build_case(
        case_id, suites, question, expect={"mentions": mentions, "not_mentions": not_mentions}
    )


def _general_knowledge_case(case_id: str, question: str, mentions: list[str]) -> Case:
    return build_case(
        case_id,
        ["tool_selection", "grounding", "voice"],
        question,
        expect={"tool": None, "mentions": mentions, "not_mentions": HAND_BACK_BANS},
    )
