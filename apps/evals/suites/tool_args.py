"""Scores whether the expected tool received arguments containing the expected values."""

# right tool, wrong arguments is still wrong. calling calculate with the wrong date gives a very
# confident wrong answer.

from __future__ import annotations

import json
from typing import Any

from evals.core.types import EvalCase, Score, TurnResult


def score(case: EvalCase, turns: list[TurnResult]) -> Score | None:
    """Passes when a call of the expected tool carries the expected values; None without them."""
    expected = case.expect.tool_args_contain
    if not expected:
        return None
    calls = [
        call for turn in turns for call in turn.tool_calls() if call["tool"] == case.expect.tool
    ]
    if not calls:
        return Score(passed=False, detail=f"{case.expect.tool} was not called")
    unreadable = 0
    for call in calls:
        args = _parse_args(call.get("arguments", {}))
        if args is None:
            unreadable += 1
        elif _contains(args, expected):
            return Score(passed=True, detail=f"arguments contained {expected}")
    detail = f"no call contained {expected}"
    if unreadable:
        detail += f"; {unreadable} of {len(calls)} calls had arguments that are not a JSON object"
    return Score(passed=False, detail=detail)


# the model writes its arguments as a json STRING, so they can come here as text that we still have
# to parse, and sometimes its not even valid json.
def _parse_args(raw: Any) -> dict[str, Any] | None:
    """The arguments of a call as a dict, or None when they are not a JSON object."""
    if isinstance(raw, str):
        try:
            raw = json.loads(raw)
        except json.JSONDecodeError:
            return None
    return raw if isinstance(raw, dict) else None


# contains, not equals. for "library hours" the model can search "hayden library hours today" or
# "hayden hours", both are fine. we only care that the important bit is in there.
def _contains(args: dict[str, Any], expected: dict[str, str]) -> bool:
    for name, value in expected.items():
        if name not in args or value.lower() not in json.dumps(args[name]).lower():
            return False
    return True
