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
from pathlib import Path
from typing import Any

USER_RE = re.compile(r"The user is `eval-([^`]+)`\.")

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

HAND_BACK_PHRASES = (
    "visit the",
    "contact the",
    "reach out to",
    "check the asu website",
    "search for",
    "check online",
    "go to the website",
    "check the website",
)


def parse_args_dict(raw: Any) -> dict[str, Any] | None:
    if isinstance(raw, dict):
        return raw
    if isinstance(raw, str):
        try:
            parsed = json.loads(raw)
            if isinstance(parsed, dict):
                return parsed
        except json.JSONDecodeError:
            return None
    return None


# the api gives arguments as a json string, but qwens chat template goes over them one by one, so
# it needs a real dict. a call we cant parse gives None, and then we dont train on that step.
def normalize_tool_calls(tcs: list[dict[str, Any]] | None) -> list[dict[str, Any]] | None:
    if not tcs:
        return []
    out: list[dict[str, Any]] = []
    for tc in tcs:
        fn = tc.get("function") or {}
        name = (fn.get("name") or "").strip()
        if not name:
            return None
        args_dict = parse_args_dict(fn.get("arguments", {}))
        if args_dict is None:
            return None
        out.append(
            {
                "id": tc.get("id") or "",
                "type": "function",
                "function": {"name": name, "arguments": args_dict},
            }
        )
    return out


def content_to_str(raw: Any) -> str:
    if isinstance(raw, str):
        return raw
    if isinstance(raw, list):
        parts: list[str] = []
        for item in raw:
            if isinstance(item, dict) and "text" in item:
                parts.append(str(item["text"]))
            elif isinstance(item, str):
                parts.append(item)
        return "\n".join(parts)
    return ""


def normalize_messages(messages: list[dict[str, Any]]) -> list[dict[str, Any]] | None:
    norm: list[dict[str, Any]] = []
    for m in messages:
        role = m.get("role")
        txt = content_to_str(m.get("content"))
        if role == "assistant":
            entry: dict[str, Any] = {"role": "assistant", "content": txt}
            if m.get("reasoning_content"):
                entry["reasoning_content"] = m["reasoning_content"]
            if m.get("tool_calls"):
                tcs = normalize_tool_calls(m["tool_calls"])
                if tcs is None:
                    return None
                entry["tool_calls"] = tcs
            norm.append(entry)
        elif role == "tool":
            norm.append(
                {
                    "role": "tool",
                    "content": txt,
                    **({"tool_call_id": m["tool_call_id"]} if m.get("tool_call_id") else {}),
                    **({"name": m["name"]} if m.get("name") else {}),
                }
            )
        else:
            norm.append({"role": role, "content": txt})
    return norm


def process_rollout(rollout_dir: Path) -> tuple[dict[str, list[dict[str, Any]]], dict[str, Any]]:
    report_path = rollout_dir / "report.json"
    proxy_path = rollout_dir / "proxy_calls.jsonl"
    if not report_path.exists() or not proxy_path.exists():
        raise FileNotFoundError(f"Missing report.json or proxy_calls.jsonl in {rollout_dir}")

    report = json.loads(report_path.read_text(encoding="utf-8"))
    by_case: dict[str, list[dict[str, Any]]] = defaultdict(list)
    for r in report["results"]:
        by_case[r["case_id"]].append(r)

    # all() and not any(). one failed grader and the whole case is out.
    passed_cases = {
        cid for cid, rs in by_case.items() if rs and all(x["score"]["passed"] for x in rs)
    }
    failed_cases = sorted(set(by_case) - passed_cases)

    # Group proxy calls by case_id
    calls_by_case: dict[str, list[dict[str, Any]]] = defaultdict(list)
    current_cid: str | None = None
    unmatched = 0

    for line in proxy_path.read_text(encoding="utf-8").splitlines():
        if not line.strip():
            continue
        rec = json.loads(line)
        req = rec.get("request") or {}
        msgs = req.get("messages") or []
        sys_txt = ""
        if msgs and msgs[0].get("role") == "system":
            sys_txt = content_to_str(msgs[0].get("content"))

        # the log is just a flat list of calls, nothing says which case they belong to. but the
        # prompt has "The user is `eval-<case id>`", so we can read it from there.
        m = USER_RE.search(sys_txt)
        if m:
            current_cid = m.group(1)
            rec["_step_type"] = "agent"
            calls_by_case[current_cid].append(rec)
        # the grounding check is a separate small call with no user in it. it always comes right
        # after the turn it checks, so it belongs to the last case we saw.
        elif sys_txt.startswith("You check one reply that Sparky") and current_cid is not None:
            rec["_step_type"] = "grounding_check"
            calls_by_case[current_cid].append(rec)
        else:
            unmatched += 1

    kept_by_case: dict[str, list[dict[str, Any]]] = {}
    dropped_reasons: Counter[str] = Counter()

    for cid in sorted(passed_cases):
        raw_calls = calls_by_case.get(cid, [])
        if not raw_calls:
            dropped_reasons["no_proxy_calls"] += 1
            continue

        # Validate steps of this passing case cleanly:
        # Keep high-quality steps (initial decisions, read_page/calculate/remember pivots,
        # clean final answers, and valid grounding checks) while excluding empty Voyager
        # tools=0 glitches or redundant late search-spam steps.
        valid_steps: list[dict[str, Any]] = []
        case_ok = True
        seen_tc_sigs: set[tuple[str, str]] = set()
        agent_step_idx = 0
        has_bad_final = False

        for rec in raw_calls:
            if rec.get("status") != 200:
                dropped_reasons["non_200_step"] += 1
                continue
            req = rec["request"]
            resp = rec.get("response") or {}
            step_type = rec["_step_type"]
            content = (resp.get("content") or "").strip()
            reasoning = (resp.get("reasoning_content") or "").strip()
            tcs = normalize_tool_calls(resp.get("tool_calls"))
            if tcs is None:
                dropped_reasons["bad_tool_call_json"] += 1
                case_ok = False
                break

            if step_type == "grounding_check":
                if content not in ("LOOK", "OK"):
                    continue
                norm_msgs = normalize_messages(req.get("messages") or [])
                if not norm_msgs:
                    continue
                valid_steps.append(
                    {
                        "case_id": cid,
                        "rollout": rollout_dir.name,
                        "step_type": "grounding_check",
                        "messages": norm_msgs,
                        "tools": None,
                        "enable_thinking": False,
                        "assistant": {"content": content, "reasoning_content": "", "tool_calls": []},
                    }
                )
                continue

            # Agent step
            agent_step_idx += 1
            if not content and not tcs:
                # Skip Voyager empty tools=0 glitch without throwing away earlier clean steps
                dropped_reasons["skipped_empty_step"] += 1
                continue

            if tcs:
                step_sigs = [
                    (
                        tc["function"]["name"],
                        json.dumps(tc["function"]["arguments"], sort_keys=True),
                    )
                    for tc in tcs
                ]
                # Skip duplicate tool calls
                if any(s in seen_tc_sigs for s in step_sigs):
                    dropped_reasons["skipped_dup_tc_step"] += 1
                    continue
                seen_tc_sigs.update(step_sigs)

                # a model that searches, searches and searches again never answers. those steps
                # are "right" one by one, but we dont want to teach the habit.
                # Skip redundant late search-only spam steps (step >= 3 with only search)
                tc_names = {tc["function"]["name"] for tc in tcs}
                if agent_step_idx >= 3 and tc_names == {"search"}:
                    dropped_reasons["skipped_late_search_loop"] += 1
                    continue
            else:
                low = content.lower()
                if any(term in low for term in INTERNAL_LEAKS):
                    dropped_reasons["internal_leak"] += 1
                    has_bad_final = True
                    continue
                if not cid.startswith("ref-") and any(p in low for p in HAND_BACK_PHRASES):
                    dropped_reasons["hand_back_phrase"] += 1
                    has_bad_final = True
                    continue
                # Skip broken tools=0 pseudo-tool-intent replies
                if not req.get("tools") and any(
                    pat in low for pat in ("let me read that", "let me try reading", "let me search")
                ):
                    dropped_reasons["skipped_broken_answer_only"] += 1
                    continue

            norm_msgs = normalize_messages(req.get("messages") or [])
            if not norm_msgs:
                dropped_reasons["bad_history_msgs"] += 1
                continue

            ctk = req.get("chat_template_kwargs") or {}
            enable_thinking = bool(ctk.get("enable_thinking", False))
            # if thinking was off, dont teach thoughts. otherwise it learns to think out loud
            # exactly when we told it not to.
            if not enable_thinking:
                reasoning = ""

            valid_steps.append(
                {
                    "case_id": cid,
                    "rollout": rollout_dir.name,
                    "step_type": "agent",
                    "messages": norm_msgs,
                    "tools": req.get("tools") or None,
                    "enable_thinking": enable_thinking,
                    "assistant": {
                        "content": content,
                        "reasoning_content": reasoning,
                        "tool_calls": tcs,
                    },
                }
            )

        if has_bad_final:
            case_ok = False

        if case_ok and any(s["step_type"] == "agent" for s in valid_steps):
            kept_by_case[cid] = valid_steps

    stats = {
        "rollout": rollout_dir.name,
        "total_cases": len(by_case),
        "passed_cases": len(passed_cases),
        "kept_cases": len(kept_by_case),
        "failed_cases": failed_cases,
        "unmatched_proxy_calls": unmatched,
        "dropped_reasons": dict(dropped_reasons),
        "suites": {s["suite"]: f"{s['passed']}/{s['total']}" for s in report["suites"]},
    }
    return kept_by_case, stats


def main() -> None:
    p = argparse.ArgumentParser()
    p.add_argument("--rollouts", nargs="+", required=True)
    p.add_argument("--out", required=True)
    p.add_argument("--failed-out", default="", help="Optional path to write failed case IDs")
    p.add_argument("--max-per-case", type=int, default=2)
    args = p.parse_args()

    all_kept: dict[str, list[list[dict[str, Any]]]] = defaultdict(list)
    all_seen_cases: set[str] = set()
    all_passed_cases: set[str] = set()

    for rdir in args.rollouts:
        kept, st = process_rollout(Path(rdir))
        print(
            f"[{st['rollout']}] passed={st['passed_cases']}/{st['total_cases']} "
            f"kept={st['kept_cases']} dropped={st['dropped_reasons']} suites={st['suites']}"
        )
        all_seen_cases.update(st["failed_cases"])
        all_seen_cases.update(kept.keys())
        all_passed_cases.update(kept.keys())
        for cid, steps in kept.items():
            # max 2 per case. an easy question passes in every rollout, and without a cap the data
            # would be mostly easy questions.
            if len(all_kept[cid]) < args.max_per_case:
                all_kept[cid].append(steps)

    out_path = Path(args.out)
    out_path.parent.mkdir(parents=True, exist_ok=True)
    total_steps = 0
    step_types: Counter[str] = Counter()
    thinking_counts: Counter[bool] = Counter()
    tool_counts: Counter[str] = Counter()

    with out_path.open("w", encoding="utf-8") as f:
        for cid in sorted(all_kept):
            for traj in all_kept[cid]:
                for step in traj:
                    f.write(json.dumps(step, ensure_ascii=False) + "\n")
                    total_steps += 1
                    step_types[step["step_type"]] += 1
                    thinking_counts[step["enable_thinking"]] += 1
                    for tc in step["assistant"]["tool_calls"]:
                        tool_counts[tc["function"]["name"]] += 1

    still_failed = sorted(all_seen_cases - all_passed_cases)
    if args.failed_out:
        Path(args.failed_out).write_text("\n".join(still_failed) + "\n", encoding="utf-8")

    print("\n=== SFT DATASET SUMMARY ===")
    print(f"Unique cases kept  : {len(all_kept)} / {len(all_seen_cases)}")
    print(f"Trajectories kept  : {sum(len(v) for v in all_kept.values())}")
    print(f"Total model steps  : {total_steps}")
    print(f"Step types         : {dict(step_types)}")
    print(f"enable_thinking    : {dict(thinking_counts)}")
    print(f"Tool calls taught  : {dict(tool_counts.most_common())}")
    print(f"Still failed cases : {len(still_failed)}")


if __name__ == "__main__":
    main()
