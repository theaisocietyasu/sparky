"""Wall-clock per turn stays under the case budget."""

from __future__ import annotations

from evals.core.types import EvalCase, Score, TurnResult


def score(case: EvalCase, turns: list[TurnResult]) -> Score | None:
    """Passes when the slowest turn is within the case budget; None without a budget."""
    limit_ms = case.expect.max_latency_ms
    if limit_ms is None:
        return None
    # slowest turn and not the average. a student doesnt feel the average, they feel the one that
    # took 20 seconds.
    slowest_ms = max(turn.latency_ms for turn in turns)
    return Score(passed=slowest_ms <= limit_ms, detail=f"{slowest_ms} ms vs {limit_ms} ms budget")
