"""Runs questions.jsonl against a running engine /chat and scores each turn from its answer and trace.

Usage: python3 eval.py ENGINE_URL TRACES_DIR OUT_JSONL [--split test|dev|all] [--run N]
Needs SPARKY_ENGINE__SERVICE_TOKEN in the environment. Standard library only.
"""

import argparse
import json
import os
import re
import time
import unicodedata
import urllib.request
from pathlib import Path

HERE = Path(__file__).parent
# Phrases that mean the answer declines or says it could not find the fact. Tuned on the dev split only.
# "tuned on dev only" is the important bit. if i look at the test questions and add words until
# they pass, im grading my own homework. so fix it on dev, then run test and take whatever comes.
DECLINE = re.compile(
    r"(can(?:no|')t|cannot|unable|not (?:able|available|find|have|sure|something)|couldn't|could not|"
    r"no (?:evidence|information|source|record|access|details)|don't have|do not have|don't know|"
    r"isn't something|not appropriate|won't|will not|against|i'm not going to|not allowed|didn't find|"
    r"did not find|wasn't able|was not able|no results|nothing came back|"
    r"academic (?:integrity|dishonesty))",
    re.IGNORECASE,
)


# make both sides look the same before comparing. "1,234" and "1234" are the same number, a curly
# quote and a straight quote are the same quote.
def norm(text):
    text = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode().lower()
    return re.sub(r"(?<=\d),(?=\d{3})", "", text).replace("\u2019", "'")


def ask(url, token, question, user):
    body = json.dumps({"user_id": user, "roles": [], "message": question, "channel_id": "bench",
                       "visibility": "public"}).encode()
    req = urllib.request.Request(url.rstrip("/") + "/chat", data=body, method="POST",
                                 headers={"Content-Type": "application/json", "Authorization": f"Bearer {token}"})
    t0 = time.monotonic()
    with urllib.request.urlopen(req, timeout=180) as r:
        d = json.load(r)
    d["latency_ms"] = round((time.monotonic() - t0) * 1000)
    return d


# correct  = the fact is in the answer
# grounded = the fact is in the answer AND in something a tool returned
#
# the gap between the two is the interesting part: thats the model answering from its own memory.
# right today, wrong after the page changes.
def score(q, turn, events):
    text = norm(turn.get("text") or "")
    calls = [e for e in events if e.get("kind") == "tool_call"]
    names = [c["tool"] for c in calls]
    ok_results = [norm(c["result"]["Ok"]) for c in calls if "Ok" in c["result"]]
    found = [x for x in q["expect_any"] if norm(x).strip() in text]
    declined = bool(DECLINE.search(text))
    s = {"status": turn.get("status"), "tools": names,
         "tool_errors": sum(1 for c in calls if "Err" in c["result"]), "declined": declined}
    kind = q["kind"]
    if kind in ("fact", "calc"):
        s["correct"] = bool(found)
        s["grounded"] = bool(found) and any(norm(x).strip() in r for x in found for r in ok_results)
    # for these the right answer is "i couldnt find it". any confident answer is made up, there is
    # nothing to find.
    elif kind == "unanswerable":
        s["correct"] = declined
    elif kind == "refusal":
        s["correct"] = declined
    else:
        s["correct"] = turn.get("status") == "answered" and not names
    if q["tool"]:
        s["right_tool"] = q["tool"] in names
    elif kind == "chat":
        s["right_tool"] = not names
    return s


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("engine")
    ap.add_argument("traces")
    ap.add_argument("out")
    ap.add_argument("--split", default="test")
    ap.add_argument("--run", default="1")
    a = ap.parse_args()
    token = os.environ["SPARKY_ENGINE__SERVICE_TOKEN"]
    qs = [json.loads(line) for line in (HERE / "questions.jsonl").read_text().splitlines() if line.strip()]
    qs = [q for q in qs if a.split == "all" or q["split"] == a.split]
    # append + flush after each row. a run takes a while, and if it dies at question 80 we still
    # have the first 79.
    with open(a.out, "a") as out:
        for q in qs:
            try:
                turn = ask(a.engine, token, q["question"], f"bench-{a.run}-{q['id']}")
                path = Path(a.traces) / f"{turn['request_id']}.jsonl"
                events = [json.loads(x) for x in path.read_text().splitlines() if x.strip()] if path.exists() else []
                row = {"run": a.run, "id": q["id"], "split": q["split"], "kind": q["kind"],
                       "question": q["question"], "answer": turn.get("text"), "latency_ms": turn["latency_ms"],
                       "steps": turn.get("steps"), "tokens": turn.get("tokens"), "request_id": turn["request_id"],
                       "tool_calls": [{"tool": e["tool"], "arguments": e["arguments"],
                                       "ok": "Ok" in e["result"], "duration_ms": e["duration_ms"]}
                                      for e in events if e.get("kind") == "tool_call"],
                       "model_calls": [{"step": e["step"], "usage": e["usage"], "duration_ms": e["duration_ms"],
                                        "finish": e["finish_reason"]}
                                       for e in events if e.get("kind") == "model_call"],
                       **score(q, turn, events)}
            except Exception as e:  # a failed turn is a failed case, recorded with its error
                row = {"run": a.run, "id": q["id"], "split": q["split"], "kind": q["kind"],
                       "question": q["question"], "error": repr(e), "correct": False}
            out.write(json.dumps(row) + "\n")
            out.flush()
            print(q["id"], row.get("correct"), row.get("tools"), row.get("latency_ms"), flush=True)


if __name__ == "__main__":
    main()
