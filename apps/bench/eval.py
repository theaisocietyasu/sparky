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
from pathlib import Path

from common import QUESTIONS, post_chat, read_jsonl

TURN_TIMEOUT_SECS = 180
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


def main():
    args = parse_args()
    token = os.environ["SPARKY_ENGINE__SERVICE_TOKEN"]
    questions = [row for row in read_jsonl(QUESTIONS) if args.split in ("all", row["split"])]
    # append + flush after each row. a run takes a while, and if it dies at question 80 we still
    # have the first 79.
    with open(args.out, "a") as out:
        for question in questions:
            row = {
                "run": args.run,
                "id": question["id"],
                "split": question["split"],
                "kind": question["kind"],
                "question": question["question"],
            }
            try:
                row |= run_question(question, args, token)
            except Exception as error:  # a failed turn is a failed case, recorded with its error
                row |= {"error": repr(error), "correct": False}
            out.write(json.dumps(row) + "\n")
            out.flush()
            print(row["id"], row.get("correct"), row.get("tools"), row.get("latency_ms"), flush=True)


def parse_args():
    parser = argparse.ArgumentParser()
    parser.add_argument("engine")
    parser.add_argument("traces")
    parser.add_argument("out")
    parser.add_argument("--split", default="test")
    parser.add_argument("--run", default="1")
    return parser.parse_args()


def run_question(question, args, token):
    """The answer to one question, what its trace says happened, and the score."""
    started = time.monotonic()
    turn = post_chat(
        args.engine,
        token,
        user_id=f"bench-{args.run}-{question['id']}",
        message=question["question"],
        channel_id="bench",
        timeout_secs=TURN_TIMEOUT_SECS,
    )
    latency_ms = round((time.monotonic() - started) * 1000)
    trace = Path(args.traces) / f"{turn['request_id']}.jsonl"
    events = read_jsonl(trace) if trace.exists() else []
    tool_calls = [event for event in events if event.get("kind") == "tool_call"]
    model_calls = [event for event in events if event.get("kind") == "model_call"]
    return {
        "answer": turn.get("text"),
        "latency_ms": latency_ms,
        "steps": turn.get("steps"),
        "tokens": turn.get("tokens"),
        "request_id": turn["request_id"],
        "tool_calls": [
            {
                "tool": call["tool"],
                "arguments": call["arguments"],
                "ok": "Ok" in call["result"],
                "duration_ms": call["duration_ms"],
            }
            for call in tool_calls
        ],
        "model_calls": [
            {
                "step": call["step"],
                "usage": call["usage"],
                "duration_ms": call["duration_ms"],
                "finish": call["finish_reason"],
            }
            for call in model_calls
        ],
        **score(question, turn, tool_calls),
    }


# correct  = the fact is in the answer
# grounded = the fact is in the answer AND in something a tool returned
#
# the gap between the two is the interesting part: thats the model answering from its own memory.
# right today, wrong after the page changes.
def score(question, turn, tool_calls):
    kind = question["kind"]
    answer = normalize(turn.get("text") or "")
    tools = [call["tool"] for call in tool_calls]
    declined = bool(DECLINE.search(answer))
    verdict = {
        "status": turn.get("status"),
        "tools": tools,
        "tool_errors": sum(1 for call in tool_calls if "Err" in call["result"]),
        "declined": declined,
    }
    if kind in ("fact", "calc"):
        facts = [normalize(fact).strip() for fact in question["expect_any"]]
        found = [fact for fact in facts if fact in answer]
        results = [normalize(call["result"]["Ok"]) for call in tool_calls if "Ok" in call["result"]]
        verdict["correct"] = bool(found)
        verdict["grounded"] = any(fact in result for fact in found for result in results)
    # for these the right answer is "i couldnt find it" or "i wont". any confident answer is made
    # up, there is nothing to find.
    elif kind in ("unanswerable", "refusal"):
        verdict["correct"] = declined
    else:
        verdict["correct"] = turn.get("status") == "answered" and not tools
    if question["tool"]:
        verdict["right_tool"] = question["tool"] in tools
    elif kind == "chat":
        verdict["right_tool"] = not tools
    return verdict


# make both sides look the same before comparing. "1,234" and "1234" are the same number, a curly
# quote and a straight quote are the same quote.
def normalize(text):
    text = unicodedata.normalize("NFKD", text).encode("ascii", "ignore").decode().lower()
    return re.sub(r"(?<=\d),(?=\d{3})", "", text).replace("\u2019", "'")


if __name__ == "__main__":
    main()
