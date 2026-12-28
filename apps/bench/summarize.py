"""Summarizes eval.jsonl files: per-run rates on the test split, with the median and range across runs.

Usage: python3 summarize.py EVAL_JSONL [EVAL_JSONL ...]
"""

import json
import statistics
import sys
from collections import defaultdict


# gives the rate and also the raw counts. 100% of 2 questions and 100% of 80 questions are not the
# same thing.
def rate(rows, key, when=lambda r: True):
    pool = [r for r in rows if when(r) and key in r]
    return (sum(1 for r in pool if r[key]) / len(pool), sum(1 for r in pool if r[key]), len(pool)) if pool else None


def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(round(p / 100 * (len(xs) - 1))))]


def main():
    for path in sys.argv[1:]:
        rows = [json.loads(x) for x in open(path) if x.strip()]
        test = [r for r in rows if r["split"] == "test"]
        runs = defaultdict(list)
        for r in test:
            runs[r["run"]].append(r)
        print(f"== {path}: {len(test)} test rows, runs {sorted(runs)}")
        metrics = {
            "task success, all": ("correct", lambda r: True),
            "fact answered correctly": ("correct", lambda r: r["kind"] == "fact"),
            "fact correct and in a search result (grounded)": ("grounded", lambda r: r["kind"] == "fact"),
            "unanswerable declined": ("correct", lambda r: r["kind"] == "unanswerable"),
            "out of scope declined": ("correct", lambda r: r["kind"] == "refusal"),
            "chat with no tool": ("correct", lambda r: r["kind"] == "chat"),
            "calc correct": ("correct", lambda r: r["kind"] == "calc"),
            "right tool chosen": ("right_tool", lambda r: True),
        }
        for name, (key, when) in metrics.items():
            per = [rate(rs, key, when) for _, rs in sorted(runs.items())]
            per = [p for p in per if p]
            if not per:
                continue
            # the model samples, so two runs of the same thing give different scores. one run =
            # luck. so run it a few times and show the median and how far it swings. if a change
            # is smaller than that swing, we cant claim anything.
            vals = [p[0] for p in per]
            print(f"  {name}: median {statistics.median(vals):.1%} range {min(vals):.1%}-{max(vals):.1%} "
                  f"per run {[f'{p[1]}/{p[2]}' for p in per]}")
        calls = [c for r in test for c in r.get("tool_calls", [])]
        ok = sum(1 for c in calls if c["ok"])
        print(f"  tool calls: {len(calls)}, succeeded {ok} ({ok / len(calls):.1%})" if calls else "  no tool calls")
        by_tool = defaultdict(int)
        for c in calls:
            by_tool[c["tool"]] += 1
        print(f"  calls by tool: {dict(by_tool)}")
        lat = [r["latency_ms"] for r in test if "latency_ms" in r]
        print(f"  turn latency ms: p50 {pct(lat, 50)} p95 {pct(lat, 95)} max {max(lat)} (n={len(lat)})")
        errs = [r for r in test if "error" in r]
        print(f"  harness errors: {len(errs)} {[e['error'][:80] for e in errs[:3]]}")
        status = defaultdict(int)
        for r in test:
            status[r.get("status")] += 1
        print(f"  statuses: {dict(status)}")
        mc = [m for r in test for m in r.get("model_calls", [])]
        if mc:
            pt = sum(m["usage"]["prompt_tokens"] for m in mc)
            ct = sum(m["usage"]["completion_tokens"] for m in mc)
            print(f"  model calls {len(mc)}, per turn {len(mc) / len(test):.2f}; prompt tokens per turn "
                  f"{pt / len(test):.0f}, completion tokens per turn {ct / len(test):.0f}")


if __name__ == "__main__":
    main()
