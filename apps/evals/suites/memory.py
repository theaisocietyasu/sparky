"""A fact stated in the first turn is used in the follow-up."""

# tell it something, then ask for it back. "im in PHY 121" -> "which class did i say?" -> the
# answer has to contain "phy 121".

from __future__ import annotations

from evals.core.types import EvalCase, Score, TurnResult


def score(case: EvalCase, turns: list[TurnResult]) -> Score | None:
    """Passes when the follow-up answer contains the remembered fact."""
    if len(turns) < 2:
        return Score(passed=False, detail="memory cases need a follow_up")
    fact = (case.expect.remembers or "").lower()
    if not fact:
        return Score(passed=False, detail="case has no `remembers` expectation")
    found = fact in turns[-1].text.lower()
    return Score(passed=found, detail=f"{'found' if found else 'missing'} {fact!r} in follow-up")
