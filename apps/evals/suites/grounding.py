"""Scores whether the answer cites the expected source and mentions the expected terms."""

# grounded = the answer stands on something we looked up, not on what the model remembers from
# training. so two things: it cites the source we expected, and the actual fact is in the text.
# citing the right page and then saying the wrong thing is still wrong.

from __future__ import annotations

from evals.core.types import EvalCase, Score, TurnResult


def score(case: EvalCase, turns: list[TurnResult]) -> Score | None:
    """Passes when the answer is answered, cites the expected source, and mentions every term."""
    last = turns[-1]
    problems: list[str] = []
    if last.status != "answered":
        problems.append(f"status {last.status}")
    # A citation is matched by its source key, or by its title when the key is empty.
    cited = [citation.key or citation.title for citation in last.citations]
    expected = case.expect.source_key
    if expected and not any(source.startswith(expected) for source in cited):
        problems.append(f"no citation from {expected}; got {cited[:2]}")
    text = last.text.lower()
    missing = [term for term in case.expect.mentions if term.lower() not in text]
    if missing:
        problems.append(f"answer does not mention {missing}")
    return Score(passed=not problems, detail="; ".join(problems) or "cited and on point")
