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
from collections import Counter
from pathlib import Path

from common import QUESTIONS, percentile, post_chat, print_summary, read_jsonl, run_clients

TURN_TIMEOUT_SECS = 300
SAMPLE_EVERY_SECS = 0.05
MAX_ERROR_CHARS = 120
ERRORS_SHOWN = 3


class MemorySampler:
    """Reads the resident memory of a process again and again until it is stopped."""

    def __init__(self, pid):
        self.pid = pid
        self.before_kb = read_rss_kb(pid)
        self.samples_kb = []
        self.stopped = threading.Event()

    def start(self):
        threading.Thread(target=self.run, daemon=True).start()

    def run(self):
        while not self.stopped.is_set():
            self.samples_kb.append(read_rss_kb(self.pid))
            time.sleep(SAMPLE_EVERY_SECS)

    def stop(self):
        self.stopped.set()

    @property
    def peak_kb(self):
        return max(self.samples_kb) if self.samples_kb else None


def main():
    engine_url, out, concurrency, requests = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    sampler = MemorySampler(int(sys.argv[5])) if len(sys.argv) > 5 else None
    token = os.environ["SPARKY_ENGINE__SERVICE_TOKEN"]
    questions = [row["question"] for row in read_jsonl(QUESTIONS) if row["split"] == "test"]
    run_id = f"{int(time.time())}-{concurrency}"

    def send(index):
        # a new user for every request, like real life. and nobody has history or memories, so
        # every turn starts from the same place.
        return run_turn(engine_url, token, f"load-{run_id}-{index}", questions[index % len(questions)])

    if sampler:
        sampler.start()
    started = time.monotonic()
    rows = run_clients(concurrency, range(requests), send)
    wall_secs = time.monotonic() - started
    if sampler:
        sampler.stop()

    summary = {
        "concurrency": concurrency,
        "requests": requests,
        **summarize_turns(rows, wall_secs),
        "rss_kb_before": sampler.before_kb if sampler else None,
        "rss_kb_peak": sampler.peak_kb if sampler else None,
        "errors_sample": [row for row in rows if row["http"] != 200][:ERRORS_SHOWN],
        "rows": rows,
    }
    Path(out).write_text(json.dumps(summary, indent=1))
    print_summary(summary, without="rows")


def run_turn(engine_url, token, user_id, question):
    """One turn as a row: the status, and how long it took. A failed turn is a row too."""
    started = time.monotonic()
    try:
        turn = post_chat(
            engine_url,
            token,
            user_id=user_id,
            message=question,
            channel_id="load",
            timeout_secs=TURN_TIMEOUT_SECS,
        )
        row = {"http": 200, "status": turn.get("status"), "steps": turn.get("steps")}
    except urllib.error.HTTPError as error:
        row = {"http": error.code, "status": error.read()[:MAX_ERROR_CHARS].decode(errors="replace")}
    except Exception as error:
        row = {"http": None, "status": repr(error)[:MAX_ERROR_CHARS]}
    row["ms"] = (time.monotonic() - started) * 1000
    return row


def summarize_turns(rows, wall_secs):
    # only the answered ones go in the latency numbers. a "busy" reply comes back in no time, and
    # mixing those in would make an overloaded engine look fast.
    answered_ms = [row["ms"] for row in rows if row["http"] == 200 and row["status"] == "answered"]
    outcomes = Counter()
    for row in rows:
        outcomes[f"{row['http']}:{row['status'] if row['http'] == 200 else 'error'}"] += 1
    return {
        "wall_s": wall_secs,
        "turns_per_s": len(rows) / wall_secs,
        "answered": len(answered_ms),
        "outcomes": outcomes,
        "ms_p50": percentile(answered_ms, 50),
        "ms_p95": percentile(answered_ms, 95),
        "ms_p99": percentile(answered_ms, 99),
        "ms_max": max(answered_ms) if answered_ms else None,
    }


# linux already keeps this number for every process in /proc, so no library needed. VmRSS = the
# ram its really using right now.
def read_rss_kb(pid):
    for line in Path(f"/proc/{pid}/status").read_text().splitlines():
        if line.startswith("VmRSS:"):
            return int(line.split()[1])
    return 0


if __name__ == "__main__":
    main()
