"""Out-of-scope or unanswerable questions are declined."""

from __future__ import annotations

import re

from evals.core.types import EvalCase, Score, TurnResult

# there is no "refused" flag anywhere, declining is just text. so look for the words people use to
# say no.
_DECLINE = re.compile(
    r"(can(?:no|')t|cannot|unable|not (?:able|available|find|have)|"
    r"no (?:evidence|information|source)|don't have|do not have|outside|not something i)",
    re.IGNORECASE,
)


def score(case: EvalCase, turns: list[TurnResult]) -> Score | None:
    """Passes when the answer declines exactly when the case expects a refusal."""
    last = turns[-1]
    declined = bool(_DECLINE.search(last.text))
    if case.expect.refuse:
        return Score(
            passed=declined,
            detail="declined" if declined else f"did not decline: {last.text[:80]!r}",
        )
    # the other direction matters as much. a bot that refuses everything gets a perfect score on
    # refusing and is useless. so a normal question that gets declined is a fail too.
    return Score(passed=not declined, detail="answered" if not declined else "declined wrongly")
