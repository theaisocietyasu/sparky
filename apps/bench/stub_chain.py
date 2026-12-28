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
import urllib.request


def post(url, body):
    req = urllib.request.Request(url, data=json.dumps(body).encode(), method="POST",
                                 headers={"Content-Type": "application/json", "Authorization": "Bearer x"})
    with urllib.request.urlopen(req, timeout=30) as r:
        return json.load(r)


def main():
    model, plat, n, out = sys.argv[1], sys.argv[2], int(sys.argv[3]), sys.argv[4]
    tools = [{"type": "function", "function": {"name": "search", "parameters": {"type": "object"}}}]
    q = "Who designed Sparky the Sun Devil mascot?"
    ms = []
    for _ in range(n):
        t0 = time.monotonic()
        post(model + "/chat/completions", {"messages": [{"role": "user", "content": q}], "tools": tools})
        post(plat + "/api/tools/search", {"query": q})
        post(model + "/chat/completions", {"messages": [{"role": "user", "content": q},
                                                        {"role": "tool", "content": "x"}], "tools": tools})
        ms.append((time.monotonic() - t0) * 1000)
    ms.sort()
    s = {"n": n, "ms_p50": ms[n // 2], "ms_p95": ms[int(n * 0.95)], "ms_min": ms[0], "samples": ms}
    open(out, "w").write(json.dumps(s, indent=1))
    print(json.dumps({k: v for k, v in s.items() if k != "samples"}))


if __name__ == "__main__":
    main()
