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

from common import percentile, print_summary, read_jsonl


def main():
    rows = []
    for path in Path(sys.argv[1]).glob("*.jsonl"):
        row = split_turn(read_jsonl(path))
        if row:
            rows.append(row)
    engine_ms = [row["engine_ms"] for row in rows]
    summary = {
        "turns": len(rows),
        "engine_ms_p50": percentile(engine_ms, 50),
        "engine_ms_p95": percentile(engine_ms, 95),
        "engine_ms_p99": percentile(engine_ms, 99),
        "total_ms_p50": percentile([row["total_ms"] for row in rows], 50),
        "model_calls_per_turn": sum(row["model_calls"] for row in rows) / len(rows),
        "rows": rows,
    }
    Path(sys.argv[2]).write_text(json.dumps(summary))
    print_summary(summary, without="rows")


def split_turn(events):
    """How the time of one turn splits up, or None when the turn never completed."""
    completed = [event for event in events if event.get("kind") == "completed"]
    if not completed:
        return None
    model_calls_ms = [event["duration_ms"] for event in events if event.get("kind") == "model_call"]
    longest_tool_ms = {}
    for event in events:
        if event.get("kind") == "tool_call":
            # max and not sum. three searches in one step run at the same time, so 200 + 300 +
            # 250 ms costs us 300, not 750.
            step = event["step"]
            longest_tool_ms[step] = max(longest_tool_ms.get(step, 0), event["duration_ms"])
    total_ms = completed[-1]["duration_ms"]
    model_ms = sum(model_calls_ms)
    tool_ms = sum(longest_tool_ms.values())
    return {
        "total_ms": total_ms,
        "model_ms": model_ms,
        "tool_ms": tool_ms,
        "engine_ms": total_ms - model_ms - tool_ms,
        "model_calls": len(model_calls_ms),
    }


if __name__ == "__main__":
    main()
