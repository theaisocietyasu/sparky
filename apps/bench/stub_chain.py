"""Baseline for the overhead test: the HTTP calls one stub turn makes, sent straight to the stubs, no engine.

One turn with the stub model is: model call (gets a search tool call), search, model call (gets the answer).
Prints the latency of that chain, N times, as JSON.

Usage: python3 stub_chain.py MODEL_URL PLATFORM_URL N OUT_JSON
"""

# to know what the engine adds, we need to know what the same work costs without it. so do the
# exact same three http calls by hand. (turn through the engine) - (this) = what we added.

import json
import sys
import time
from pathlib import Path

from common import post_json, print_summary

REQUEST_TIMEOUT_SECS = 30
QUESTION = "Who designed Sparky the Sun Devil mascot?"
TOOLS = [{"type": "function", "function": {"name": "search", "parameters": {"type": "object"}}}]


def main():
    model_url, platform_url, count, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
    samples_ms = sorted(measure_chain(model_url, platform_url) for _ in range(count))
    summary = {
        "n": count,
        "ms_p50": samples_ms[count // 2],
        "ms_p95": samples_ms[int(count * 0.95)],
        "ms_min": samples_ms[0],
        "samples": samples_ms,
    }
    Path(out).write_text(json.dumps(summary, indent=1))
    print_summary(summary, without="samples")


def measure_chain(model_url, platform_url):
    """Milliseconds for the three calls of one turn."""
    user = {"role": "user", "content": QUESTION}
    tool_result = {"role": "tool", "content": "x"}
    started = time.monotonic()
    send(model_url + "/chat/completions", {"messages": [user], "tools": TOOLS})
    send(platform_url + "/api/tools/search", {"query": QUESTION})
    send(model_url + "/chat/completions", {"messages": [user, tool_result], "tools": TOOLS})
    return (time.monotonic() - started) * 1000


def send(url, body):
    # the stubs dont check the token, but the engine sends one, so we do too.
    return post_json(url, body, token="x", timeout_secs=REQUEST_TIMEOUT_SECS)


if __name__ == "__main__":
    main()
