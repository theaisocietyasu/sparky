"""One synthetic case, in the format of the eval cases."""

from __future__ import annotations

from typing import Any

Case = dict[str, Any]

#: Phrases that send the student away instead of helping.
HAND_BACK_BANS = [
    "visit the",
    "contact the",
    "reach out to",
    "check the asu website",
    "search for",
    "check online",
    "go to the website",
    "check the website",
]


# same format as the eval cases, on purpose. so we can run them with the same runner and the same
# graders, and the graders decide which answers are good enough to learn from.
def build_case(
    case_id: str,
    suites: list[str],
    question: str,
    *,
    expect: dict[str, Any],
    follow_up: str | None = None,
    visibility: str = "public",
    new_conversation: bool = False,
) -> Case:
    case: Case = {
        "id": case_id,
        "suites": suites,
        "question": question,
        "visibility": visibility,
        "new_conversation": new_conversation,
        "roles": [],
        "expect": expect,
    }
    if follow_up is not None:
        case["follow_up"] = follow_up
    return case
