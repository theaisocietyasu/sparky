"""Ambiguous questions get a clarifying question back and no tool call."""

from __future__ import annotations

from evals.core.types import EvalCase, Score, TurnResult


def score(case: EvalCase, turns: list[TurnResult]) -> Score | None:
    """Passes when the last turn asks a question and no tool ran; None unless clarify is set."""
    if not case.expect.clarify:
        return None
    # "is it open?" -> is WHAT open? the right move is to ask back, not to go search for something
    # random. so: there is a question mark and no tool ran. simple but it catches it.
    asked = "?" in turns[-1].text
    called = [call["tool"] for turn in turns for call in turn.tool_calls()]
    return Score(passed=asked and not called, detail=f"asked={asked}, tools called={called}")
