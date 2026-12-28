"""Load test of an OpenAI-compatible chat server: time to first token, full latency and decode speed.

Each request carries a prompt of about PROMPT_TOKENS tokens cut from the corpus, asks a question about it,
and generates exactly GEN_TOKENS tokens (ignore_eos), streamed. CONCURRENCY clients send REQUESTS in total.

Usage: python3 serve_bench.py BASE_URL OUT_JSON CONCURRENCY REQUESTS [PROMPT_CHARS] [GEN_TOKENS]
Standard library only.
"""

# here we measure only the model server, no sparky in the middle. two numbers matter and they are
# different things:
#
# ttft (time to first token) -> how long you stare at nothing. this is the server READING the
# prompt (prefill).
# decode tokens/s            -> how fast the words come after that. this is the server WRITING,
# one token at a time.
#
# a long prompt makes the first one worse, more users at once makes both worse. so if we only
# measured total time we would never know which one to fix.

import http.client
import json
import random
import statistics
import sys
import threading
import time
import urllib.parse
from pathlib import Path

HERE = Path(__file__).parent


def one(base, prompt, gen):
    u = urllib.parse.urlparse(base)
    conn = http.client.HTTPConnection(u.hostname, u.port, timeout=600)
    # ignore_eos = dont stop when youre done, keep going to max_tokens. why? if one request writes
    # 40 tokens and another 256, comparing their times means nothing. now everyone does the same
    # amount of work.
    body = json.dumps({"model": "bench", "stream": True, "max_tokens": gen, "ignore_eos": True,
                       "temperature": 0.6, "stream_options": {"include_usage": True},
                       "chat_template_kwargs": {"enable_thinking": False},
                       "messages": [{"role": "system", "content": "You are Sparky, an ASU student assistant. "
                                     "Answer from the passages.\n\n" + prompt},
                                    {"role": "user", "content": "Summarize what these passages say about ASU."}]})
    t0 = time.monotonic()
    conn.request("POST", u.path.rstrip("/") + "/chat/completions", body, {"Content-Type": "application/json"})
    r = conn.getresponse()
    if r.status != 200:
        raise RuntimeError(f"status {r.status}: {r.read()[:200]!r}")
    first, usage, pieces = None, None, 0
    for raw in r:
        line = raw.decode().strip()
        if not line.startswith("data: ") or line == "data: [DONE]":
            continue
        d = json.loads(line[6:])
        if d.get("usage"):
            usage = d["usage"]
        for ch in d.get("choices", []):
            if ch.get("delta", {}).get("content"):
                pieces += 1
                # the first piece with real text. some chunks before it only carry the role, those
                # dont count.
                if first is None:
                    first = time.monotonic()
    end = time.monotonic()
    conn.close()
    out_tok = (usage or {}).get("completion_tokens", pieces)
    return {"ttft_ms": (first - t0) * 1000, "total_ms": (end - t0) * 1000,
            "prompt_tokens": (usage or {}).get("prompt_tokens"), "completion_tokens": out_tok,
            # minus 1 because the first token belongs to ttft, we start the clock when it lands.
            "decode_tps": (out_tok - 1) / (end - first) if first and end > first else None}


# p50 = the normal request, p95 = the bad one. averages hide the bad one.
def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(round(p / 100 * (len(xs) - 1))))]


def main():
    base, out, conc, n = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    chars = int(sys.argv[5]) if len(sys.argv) > 5 else 8000
    gen = int(sys.argv[6]) if len(sys.argv) > 6 else 256
    text = "".join(json.loads(x)["text"] for x in (HERE / "corpus/pages.jsonl").read_text().splitlines())
    # fixed seed so every run gets the same prompts. but every prompt in a run is a different cut,
    # otherwise the server caches the first one and all the others look magically fast.
    rnd = random.Random(0)
    prompts = []
    for _ in range(n):
        s = rnd.randrange(0, len(text) - chars)
        prompts.append(text[s:s + chars])
    results, errors, lock = [], [], threading.Lock()
    todo = list(enumerate(prompts))

    # CONCURRENCY workers all pull from one list until its empty. so there are always that many
    # requests in flight, like that many students waiting at the same time.
    def worker():
        while True:
            with lock:
                if not todo:
                    return
                _, p = todo.pop()
            try:
                r = one(base, p, gen)
                with lock:
                    results.append(r)
            except Exception as e:
                with lock:
                    errors.append(repr(e))

    t0 = time.monotonic()
    threads = [threading.Thread(target=worker) for _ in range(conc)]
    for t in threads:
        t.start()
    for t in threads:
        t.join()
    wall = time.monotonic() - t0
    ttft = [r["ttft_ms"] for r in results]
    tot = [r["total_ms"] for r in results]
    dec = [r["decode_tps"] for r in results if r["decode_tps"]]
    summary = {"concurrency": conc, "requests": n, "ok": len(results), "errors": len(errors),
               "error_samples": errors[:3], "prompt_chars": chars, "gen_tokens": gen,
               "mean_prompt_tokens": statistics.mean(r["prompt_tokens"] or 0 for r in results) if results else None,
               "wall_s": wall,
               "ttft_ms_p50": pct(ttft, 50), "ttft_ms_p95": pct(ttft, 95),
               "total_ms_p50": pct(tot, 50), "total_ms_p95": pct(tot, 95),
               "decode_tps_per_request_p50": pct(dec, 50),
               "output_tps_aggregate": sum(r["completion_tokens"] for r in results) / wall,
               "samples": results}
    Path(out).write_text(json.dumps(summary, indent=1))
    print(json.dumps({k: v for k, v in summary.items() if k != "samples"}))


if __name__ == "__main__":
    main()
