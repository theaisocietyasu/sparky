#!/usr/bin/env python3
"""Filter Sparky teacher rollouts using Sparky's own eval verdicts + quality checks into SFT JSONL.

Each output record is one exact model completion step (agent or grounding_check) from a case
that passed 100% of Sparky's own graders, with tool_call arguments normalized to dicts for
Qwen3.5's chat_template.jinja.
"""

# the teacher is good, not perfect. if we train on everything it said, the small model learns the
# mistakes too. so this file is mostly about throwing things away:
#
# 1. the case has to pass every grader. not most of them
# 2. inside a good case, drop the steps we dont want copied (same search twice, empty replies)
# 3. drop answers that say "visit the website". thats sending the student away instead of helping
#
# what is left, one line per model call: this is what you saw -> this is what you should say.

from __future__ import annotations

import argparse
import json
import re
from collections import Counter, defaultdict
from dataclasses import dataclass
from pathlib import Path
from typing import Any

from chat_messages import content_to_text, normalize_messages, normalize_tool_calls
from synth_cases.case import HAND_BACK_BANS

Step = dict[str, Any]

USER_RE = re.compile(r"The user is `eval-([^`]+)`\.")
GROUNDING_CHECK_START = "You check one reply that Sparky"
GROUNDING_VERDICTS = ("LOOK", "OK")
INTERNAL_LEAKS = (
    "search_live",
    "search_knowledge",
    "run_sandbox",
    "tool call",
    "source key",
    "source courses",
    "canvas_deadlines",
    "forget_memory",
)
UNFINISHED_ANSWERS = ("let me read that", "let me try reading", "let me search")
#: From this agent step on, a step that only searches is a loop and not progress.
LATE_STEP = 3
#: Reasons that throw the whole case out, not only the step.
SPOILS_CASE = {"bad_tool_call_json", "internal_leak", "hand_back_phrase"}


@dataclass
class Rollout:
    """One run of the teacher over the cases: what the graders said and what the proxy logged."""

    name: str
    #: case id -> True when every grader passed it.
    passed: dict[str, bool]
    #: case id -> its agent steps and grounding checks, in order.
    calls: dict[str, list[dict[str, Any]]]
    unmatched_calls: int
    suites: dict[str, str]


def main() -> None:
    args = parse_args()
    kept: dict[str, list[list[Step]]] = defaultdict(list)
    seen_cases: set[str] = set()
    for rollout_dir in args.rollouts:
        rollout = load_rollout(Path(rollout_dir))
        steps_by_case, dropped = select_steps(rollout)
        print(
            f"[{rollout.name}] passed={sum(rollout.passed.values())}/{len(rollout.passed)} "
            f"kept={len(steps_by_case)} dropped={dict(dropped)} suites={rollout.suites}"
        )
        seen_cases.update(case_id for case_id, passed in rollout.passed.items() if not passed)
        seen_cases.update(steps_by_case)
        for case_id, steps in steps_by_case.items():
            # max 2 per case. an easy question passes in every rollout, and without a cap the data
            # would be mostly easy questions.
            if len(kept[case_id]) < args.max_per_case:
                kept[case_id].append(steps)

    steps = [step for case_id in sorted(kept) for steps in kept[case_id] for step in steps]
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    lines = [json.dumps(step, ensure_ascii=False) + "\n" for step in steps]
    out.write_text("".join(lines), encoding="utf-8")

    still_failed = sorted(seen_cases - set(kept))
    if args.failed_out:
        Path(args.failed_out).write_text("\n".join(still_failed) + "\n", encoding="utf-8")
    print_summary(kept, steps, len(seen_cases), len(still_failed))


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--rollouts", nargs="+", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--failed-out", default="", help="Optional path to write failed case IDs")
    parser.add_argument("--max-per-case", type=int, default=2)
    return parser.parse_args()


def load_rollout(rollout_dir: Path) -> Rollout:
    report_path = rollout_dir / "report.json"
    proxy_path = rollout_dir / "proxy_calls.jsonl"
    if not report_path.exists() or not proxy_path.exists():
        raise FileNotFoundError(f"Missing report.json or proxy_calls.jsonl in {rollout_dir}")

    report = json.loads(report_path.read_text(encoding="utf-8"))
    passed: dict[str, bool] = {}
    for result in report["results"]:
        # one failed grader and the whole case is out.
        case_id = result["case_id"]
        passed[case_id] = passed.get(case_id, True) and bool(result["score"]["passed"])

    lines = proxy_path.read_text(encoding="utf-8").splitlines()
    calls, unmatched_calls = group_calls([json.loads(line) for line in lines if line.strip()])
    suites = {suite["suite"]: f"{suite['passed']}/{suite['total']}" for suite in report["suites"]}
    return Rollout(rollout_dir.name, passed, calls, unmatched_calls, suites)


def group_calls(calls: list[dict[str, Any]]) -> tuple[dict[str, list[dict[str, Any]]], int]:
    """The calls of each case, and how many belong to none."""
    by_case: dict[str, list[dict[str, Any]]] = defaultdict(list)
    case_id: str | None = None
    unmatched = 0
    for call in calls:
        messages = (call.get("request") or {}).get("messages") or []
        system = ""
        if messages and messages[0].get("role") == "system":
            system = content_to_text(messages[0].get("content"))
        # the log is just a flat list of calls, nothing says which case they belong to. but the
        # prompt has "The user is `eval-<case id>`", so we can read it from there.
        user = USER_RE.search(system)
        if user:
            case_id = user.group(1)
            by_case[case_id].append({**call, "step_type": "agent"})
        # the grounding check is a separate small call with no user in it. it always comes right
        # after the turn it checks, so it belongs to the last case we saw.
        elif system.startswith(GROUNDING_CHECK_START) and case_id is not None:
            by_case[case_id].append({**call, "step_type": "grounding_check"})
        else:
            unmatched += 1
    return by_case, unmatched


def select_steps(rollout: Rollout) -> tuple[dict[str, list[Step]], Counter[str]]:
    """The steps worth copying of every passed case, and why the others were dropped."""
    kept: dict[str, list[Step]] = {}
    dropped: Counter[str] = Counter()
    for case_id in sorted(rollout.passed):
        if not rollout.passed[case_id]:
            continue
        calls = rollout.calls.get(case_id, [])
        if not calls:
            dropped["no_proxy_calls"] += 1
            continue
        selector = StepSelector(case_id, rollout.name)
        for call in calls:
            selector.add(call)
        dropped += selector.dropped
        if selector.is_usable:
            kept[case_id] = selector.steps
    return kept, dropped


class StepSelector:
    """Goes over the calls of one passed case and keeps the steps we want copied.

    The good steps stay (first decisions, reading a page, clean final answers, grounding checks),
    also when an empty reply or a search loop later in the same case is dropped.
    """

    def __init__(self, case_id: str, rollout_name: str):
        self.case_id = case_id
        self.rollout_name = rollout_name
        self.steps: list[Step] = []
        self.dropped: Counter[str] = Counter()
        self.agent_steps = 0
        self.seen_calls: set[tuple[str, str]] = set()

    @property
    def is_usable(self) -> bool:
        has_agent_step = any(step["step_type"] == "agent" for step in self.steps)
        return has_agent_step and not SPOILS_CASE & self.dropped.keys()

    def add(self, call: dict[str, Any]) -> None:
        # the case is out already, so theres nothing to learn from the rest of it.
        if "bad_tool_call_json" in self.dropped:
            return
        if call.get("status") != 200:
            self.dropped["non_200_step"] += 1
            return
        response = call.get("response") or {}
        tool_calls = normalize_tool_calls(response.get("tool_calls"))
        if tool_calls is None:
            self.dropped["bad_tool_call_json"] += 1
        elif call["step_type"] == "grounding_check":
            self.add_grounding_check(call["request"], response)
        else:
            self.add_agent_step(call["request"], response, tool_calls)

    def add_grounding_check(self, request: dict[str, Any], response: dict[str, Any]) -> None:
        verdict = (response.get("content") or "").strip()
        messages = normalize_messages(request.get("messages") or [])
        if verdict in GROUNDING_VERDICTS and messages:
            self.keep("grounding_check", messages, content=verdict)

    def add_agent_step(
        self, request: dict[str, Any], response: dict[str, Any], tool_calls: list[dict[str, Any]]
    ) -> None:
        self.agent_steps += 1
        content = (response.get("content") or "").strip()
        tools = request.get("tools") or None
        if tool_calls:
            reason = self.reason_to_drop_calls(tool_calls)
        else:
            reason = self.reason_to_drop_answer(content, has_tools=bool(tools))
        messages = normalize_messages(request.get("messages") or [])
        if not reason and not messages:
            reason = "bad_history_msgs"
        if reason:
            self.dropped[reason] += 1
            return

        template_args = request.get("chat_template_kwargs") or {}
        enable_thinking = bool(template_args.get("enable_thinking", False))
        # if thinking was off, dont teach thoughts. otherwise it learns to think out loud
        # exactly when we told it not to.
        reasoning = (response.get("reasoning_content") or "").strip() if enable_thinking else ""
        self.keep(
            "agent",
            messages,
            tools=tools,
            enable_thinking=enable_thinking,
            content=content,
            reasoning=reasoning,
            tool_calls=tool_calls,
        )

    def reason_to_drop_calls(self, tool_calls: list[dict[str, Any]]) -> str | None:
        functions = [call["function"] for call in tool_calls]
        signatures = {
            (function["name"], json.dumps(function["arguments"], sort_keys=True))
            for function in functions
        }
        if signatures & self.seen_calls:
            return "skipped_dup_tc_step"
        self.seen_calls |= signatures
        # a model that searches, searches and searches again never answers. those steps are
        # "right" one by one, but we dont want to teach the habit.
        only_searches = all(function["name"] == "search" for function in functions)
        if self.agent_steps >= LATE_STEP and only_searches:
            return "skipped_late_search_loop"
        return None

    def reason_to_drop_answer(self, content: str, *, has_tools: bool) -> str | None:
        answer = content.lower()
        if not answer:
            return "skipped_empty_step"
        if any(term in answer for term in INTERNAL_LEAKS):
            return "internal_leak"
        # a refusal may say where to go instead. everywhere else its handing the student back.
        is_refusal = self.case_id.startswith("ref-")
        if not is_refusal and any(phrase in answer for phrase in HAND_BACK_BANS):
            return "hand_back_phrase"
        # it was out of tools and still says it will go and look.
        if not has_tools and any(phrase in answer for phrase in UNFINISHED_ANSWERS):
            return "skipped_broken_answer_only"
        return None

    def keep(
        self,
        step_type: str,
        messages: list[dict[str, Any]],
        *,
        content: str,
        tools: list[dict[str, Any]] | None = None,
        enable_thinking: bool = False,
        reasoning: str = "",
        tool_calls: list[dict[str, Any]] | None = None,
    ) -> None:
        self.steps.append(
            {
                "case_id": self.case_id,
                "rollout": self.rollout_name,
                "step_type": step_type,
                "messages": messages,
                "tools": tools,
                "enable_thinking": enable_thinking,
                "assistant": {
                    "content": content,
                    "reasoning_content": reasoning,
                    "tool_calls": tool_calls or [],
                },
            }
        )


def print_summary(
    kept: dict[str, list[list[Step]]], steps: list[Step], seen_cases: int, still_failed: int
) -> None:
    step_types = Counter(step["step_type"] for step in steps)
    thinking = Counter(step["enable_thinking"] for step in steps)
    tools = Counter(
        call["function"]["name"] for step in steps for call in step["assistant"]["tool_calls"]
    )
    print("\n=== SFT DATASET SUMMARY ===")
    print(f"Unique cases kept  : {len(kept)} / {seen_cases}")
    print(f"Trajectories kept  : {sum(len(trajectories) for trajectories in kept.values())}")
    print(f"Total model steps  : {len(steps)}")
    print(f"Step types         : {dict(step_types)}")
    print(f"enable_thinking    : {dict(thinking)}")
    print(f"Tool calls taught  : {dict(tools.most_common())}")
    print(f"Still failed cases : {still_failed}")


if __name__ == "__main__":
    main()
