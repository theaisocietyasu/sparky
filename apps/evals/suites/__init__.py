"""One module per suite, each exposing score(case, turns). A suite is a registry entry."""

# a suite is just one function: score(case, turns) -> passed or not, and why. thats the whole
# interface.
#
# but why plain string checks and not ask another llm to judge? because a judge costs money, takes
# time and changes its mind between runs. "is the word in the answer" gives the same result every
# time, so when a number moves its sparky that moved and not the judge. the cost is we have to
# write the cases carefully.

from __future__ import annotations

from collections.abc import Callable

from evals.core.types import EvalCase, Score, TurnResult
from evals.suites import (
    clarification,
    grounding,
    latency,
    memory,
    permissions,
    personal,
    refusal,
    tool_args,
    tool_selection,
    voice,
)

Scorer = Callable[[EvalCase, list[TurnResult]], Score | None]

_MODULES = (
    tool_selection,
    tool_args,
    grounding,
    voice,
    memory,
    personal,
    permissions,
    clarification,
    refusal,
    latency,
)

#: Every suite by name, in report order.
SUITES: dict[str, Scorer] = {
    module.__name__.rsplit(".", 1)[-1]: module.score for module in _MODULES
}
