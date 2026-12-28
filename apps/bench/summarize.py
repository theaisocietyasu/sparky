"""Summarizes eval.jsonl files: per-run rates on the test split, with the median and range across runs.

Usage: python3 summarize.py EVAL_JSONL [EVAL_JSONL ...]
"""

import statistics
import sys
from collections import Counter, defaultdict

from common import percentile, read_jsonl

# What is reported: its name, the field of a row that says pass or fail, and the kind of question it
# counts (None for all).
METRICS = [
    ("task success, all", "correct", None),
    ("fact answered correctly", "correct", "fact"),
    ("fact correct and in a search result (grounded)", "grounded", "fact"),
    ("unanswerable declined", "correct", "unanswerable"),
    ("out of scope declined", "correct", "refusal"),
    ("chat with no tool", "correct", "chat"),
    ("calc correct", "correct", "calc"),
    ("right tool chosen", "right_tool", None),
]
ERRORS_SHOWN = 3
MAX_ERROR_CHARS = 80


def main():
    for path in sys.argv[1:]:
        rows = [row for row in read_jsonl(path) if row["split"] == "test"]
        runs = defaultdict(list)
        for row in rows:
            runs[row["run"]].append(row)
        print(f"== {path}: {len(rows)} test rows, runs {sorted(runs)}")
        print_rates(runs)
        print_tools(rows)
        print_turns(rows)
        print_model_calls(rows)


# the model samples, so two runs of the same thing give different scores. one run = luck. so run
# it a few times and show the median and how far it swings. if a change is smaller than that
# swing, we cant claim anything.
def print_rates(runs):
    for name, field, kind in METRICS:
        # the raw counts too. 100% of 2 questions and 100% of 80 questions are not the same thing.
        rates, counts = [], []
        for _, rows in sorted(runs.items()):
            passed = [row[field] for row in rows if kind in (None, row["kind"]) and field in row]
            if passed:
                rates.append(sum(passed) / len(passed))
                counts.append(f"{sum(passed)}/{len(passed)}")
        if rates:
            print(f"  {name}: median {statistics.median(rates):.1%} "
                  f"range {min(rates):.1%}-{max(rates):.1%} per run {counts}")


def print_tools(rows):
    calls = [call for row in rows for call in row.get("tool_calls", [])]
    if calls:
        succeeded = sum(1 for call in calls if call["ok"])
        print(f"  tool calls: {len(calls)}, succeeded {succeeded} ({succeeded / len(calls):.1%})")
    else:
        print("  no tool calls")
    print(f"  calls by tool: {dict(Counter(call['tool'] for call in calls))}")


def print_turns(rows):
    latency_ms = [row["latency_ms"] for row in rows if "latency_ms" in row]
    print(f"  turn latency ms: p50 {percentile(latency_ms, 50)} p95 {percentile(latency_ms, 95)} "
          f"max {max(latency_ms)} (n={len(latency_ms)})")
    errors = [row["error"] for row in rows if "error" in row]
    print(f"  harness errors: {len(errors)} {[error[:MAX_ERROR_CHARS] for error in errors[:ERRORS_SHOWN]]}")
    print(f"  statuses: {dict(Counter(row.get('status') for row in rows))}")


def print_model_calls(rows):
    usages = [call["usage"] for row in rows for call in row.get("model_calls", [])]
    if not usages:
        return
    turns = len(rows)
    prompt_tokens = sum(usage["prompt_tokens"] for usage in usages)
    completion_tokens = sum(usage["completion_tokens"] for usage in usages)
    print(f"  model calls {len(usages)}, per turn {len(usages) / turns:.2f}; "
          f"prompt tokens per turn {prompt_tokens / turns:.0f}, "
          f"completion tokens per turn {completion_tokens / turns:.0f}")


if __name__ == "__main__":
    main()
