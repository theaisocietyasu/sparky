"""Time a turn spends in the engine itself, from its JSONL traces.

For each trace: Completed.duration_ms minus the wall time of its model calls and tool calls. Tools in one
step run in parallel, so each step counts its longest tool call. Prints percentiles as JSON.

Usage: python3 trace_overhead.py TRACES_DIR OUT_JSON
"""

# a turn takes 4 seconds. how much of that is us and how much is waiting for the model? total -
# model time - tool time = the engine itself. this is the part our own code is responsible for.

import json
import sys
from pathlib import Path


def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(round(p / 100 * (len(xs) - 1))))]


def main():
    rows = []
    for f in Path(sys.argv[1]).glob("*.jsonl"):
        ev = [json.loads(x) for x in f.read_text().splitlines() if x.strip()]
        done = [e for e in ev if e.get("kind") == "completed"]
        if not done:
            continue
        model = sum(e["duration_ms"] for e in ev if e.get("kind") == "model_call")
        steps = {}
        for e in ev:
            if e.get("kind") == "tool_call":
                # max and not sum. three searches in one step run at the same time, so 200 + 300 +
                # 250 ms costs us 300, not 750.
                steps[e["step"]] = max(steps.get(e["step"], 0), e["duration_ms"])
        total = done[-1]["duration_ms"]
        rows.append({"total_ms": total, "model_ms": model, "tool_ms": sum(steps.values()),
                     "engine_ms": total - model - sum(steps.values()),
                     "model_calls": sum(1 for e in ev if e.get("kind") == "model_call")})
    eng = [r["engine_ms"] for r in rows]
    s = {"turns": len(rows), "engine_ms_p50": pct(eng, 50), "engine_ms_p95": pct(eng, 95),
         "engine_ms_p99": pct(eng, 99), "total_ms_p50": pct([r["total_ms"] for r in rows], 50),
         "model_calls_per_turn": sum(r["model_calls"] for r in rows) / len(rows)}
    Path(sys.argv[2]).write_text(json.dumps({**s, "rows": rows}))
    print(json.dumps(s))


if __name__ == "__main__":
    main()
