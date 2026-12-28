"""Concurrent turns against the engine /chat: turn latency, outcomes, and the engine's resident memory.

CONCURRENCY clients send REQUESTS turns in total, each as its own user with a new conversation, cycling
through the test questions. With PID, the engine's VmRSS is sampled every 50 ms.

Usage: python3 engine_load.py ENGINE_URL OUT_JSON CONCURRENCY REQUESTS [PID]
Needs SPARKY_ENGINE__SERVICE_TOKEN. Standard library only.
"""

# serve_bench hits the model alone, this one hits the whole engine with many students at once.
# what are we looking for? does it stay honest when its full (busy, not hanging) and does the
# memory keep growing.

import json
import os
import sys
import threading
import time
import urllib.error
import urllib.request
from pathlib import Path

HERE = Path(__file__).parent


# linux already keeps this number for every process in /proc, so no library needed. VmRSS = the
# ram its really using right now.
def rss_kb(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            return int(line.split()[1])
    return 0


def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(round(p / 100 * (len(xs) - 1))))] if xs else None


def main():
    url, out, conc, n = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    pid = int(sys.argv[5]) if len(sys.argv) > 5 else None
    token = os.environ["SPARKY_ENGINE__SERVICE_TOKEN"]
    qs = [json.loads(x)["question"] for x in (HERE / "questions.jsonl").read_text().splitlines()
          if x.strip() and json.loads(x)["split"] == "test"]
    tag = f"{int(time.time())}-{conc}"
    todo = list(range(n))
    rows, lock, stop = [], threading.Lock(), threading.Event()
    rss = []

    def sampler():
        while not stop.is_set():
            rss.append(rss_kb(pid))
            time.sleep(0.05)

    def worker():
        while True:
            with lock:
                if not todo:
                    return
                i = todo.pop()
            # a new user for every request, like real life. and nobody has history or memories, so
            # every turn starts from the same place.
            body = json.dumps({"user_id": f"load-{tag}-{i}", "roles": [], "message": qs[i % len(qs)],
                               "channel_id": "load", "visibility": "public"}).encode()
            req = urllib.request.Request(url.rstrip("/") + "/chat", data=body, method="POST", headers={
                "Content-Type": "application/json", "Authorization": f"Bearer {token}"})
            t0 = time.monotonic()
            try:
                with urllib.request.urlopen(req, timeout=300) as r:
                    d = json.load(r)
                row = {"http": 200, "status": d.get("status"), "steps": d.get("steps")}
            except urllib.error.HTTPError as e:
                row = {"http": e.code, "status": e.read()[:120].decode(errors="replace")}
            except Exception as e:
                row = {"http": None, "status": repr(e)[:120]}
            row["ms"] = (time.monotonic() - t0) * 1000
            with lock:
                rows.append(row)

    base_rss = rss_kb(pid) if pid else None
    if pid:
        threading.Thread(target=sampler, daemon=True).start()
    t0 = time.monotonic()
    ts = [threading.Thread(target=worker) for _ in range(conc)]
    for t in ts:
        t.start()
    for t in ts:
        t.join()
    wall = time.monotonic() - t0
    stop.set()
    # only the answered ones go in the latency numbers. a "busy" reply comes back in no time, and
    # mixing those in would make an overloaded engine look fast.
    ok = [r["ms"] for r in rows if r["http"] == 200 and r["status"] == "answered"]
    by = {}
    for r in rows:
        k = f"{r['http']}:{r['status'] if r['http'] == 200 else 'error'}"
        by[k] = by.get(k, 0) + 1
    s = {"concurrency": conc, "requests": n, "wall_s": wall, "turns_per_s": len(rows) / wall,
         "answered": len(ok), "outcomes": by,
         "ms_p50": pct(ok, 50), "ms_p95": pct(ok, 95), "ms_p99": pct(ok, 99), "ms_max": max(ok) if ok else None,
         "rss_kb_before": base_rss, "rss_kb_peak": max(rss) if rss else None,
         "errors_sample": [r for r in rows if r["http"] != 200][:3], "rows": rows}
    Path(out).write_text(json.dumps(s, indent=1))
    print(json.dumps({k: v for k, v in s.items() if k != "rows"}), flush=True)


if __name__ == "__main__":
    main()
