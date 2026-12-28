"""What every benchmark here needs: jsonl files, one JSON request, percentiles, and many clients at once."""

import json
import threading
import urllib.request
from pathlib import Path

HERE = Path(__file__).parent
QUESTIONS = HERE / "questions.jsonl"
CORPUS = HERE / "corpus" / "pages.jsonl"


def read_jsonl(path):
    """One dict per line. Empty lines are skipped."""
    return [json.loads(line) for line in Path(path).read_text().splitlines() if line.strip()]


def post_json(url, body, *, token, timeout_secs):
    """Sends body as JSON and returns the JSON that comes back. An error status raises HTTPError."""
    headers = {"Content-Type": "application/json", "Authorization": f"Bearer {token}"}
    request = urllib.request.Request(url, data=json.dumps(body).encode(), method="POST", headers=headers)
    with urllib.request.urlopen(request, timeout=timeout_secs) as response:
        return json.load(response)


def post_chat(engine_url, token, *, user_id, message, channel_id, timeout_secs):
    """One turn with the engine, as a student with no roles in a public channel."""
    body = {
        "user_id": user_id,
        "roles": [],
        "message": message,
        "channel_id": channel_id,
        "visibility": "public",
    }
    return post_json(engine_url.rstrip("/") + "/chat", body, token=token, timeout_secs=timeout_secs)


# p50 = the normal request, p95 = the bad one. averages hide the bad one.
def percentile(values, percent):
    """The value at percent of the sorted values, or None when there are none."""
    if not values:
        return None
    ordered = sorted(values)
    return ordered[round(percent / 100 * (len(ordered) - 1))]


# CONCURRENCY clients all pull from one list until its empty. so there are always that many
# requests in flight, like that many students waiting at the same time.
def run_clients(concurrency, jobs, send):
    """Calls send(job) for every job from concurrency threads and returns what each call returned."""
    waiting, results, lock = list(jobs), [], threading.Lock()

    def client():
        while True:
            with lock:
                if not waiting:
                    return
                job = waiting.pop()
            result = send(job)
            with lock:
                results.append(result)

    threads = [threading.Thread(target=client) for _ in range(concurrency)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    return results


def print_summary(summary, *, without):
    """The summary as one line of JSON, without the key that holds every single request."""
    print(json.dumps({key: value for key, value in summary.items() if key != without}), flush=True)
