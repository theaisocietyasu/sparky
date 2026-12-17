"""Load test of an OpenAI-compatible chat server: time to first token, full latency and decode speed.

Each request carries a prompt of about PROMPT_TOKENS tokens cut from the corpus, asks a question about it,
and generates exactly GEN_TOKENS tokens (ignore_eos), streamed. CONCURRENCY clients send REQUESTS in total.

Usage: python3 serve_bench.py BASE_URL OUT_JSON CONCURRENCY REQUESTS [PROMPT_CHARS] [GEN_TOKENS]
Standard library only.
"""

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
                if first is None:
                    first = time.monotonic()
    end = time.monotonic()
    conn.close()
    out_tok = (usage or {}).get("completion_tokens", pieces)
    return {"ttft_ms": (first - t0) * 1000, "total_ms": (end - t0) * 1000,
            "prompt_tokens": (usage or {}).get("prompt_tokens"), "completion_tokens": out_tok,
            "decode_tps": (out_tok - 1) / (end - first) if first and end > first else None}


def pct(xs, p):
    xs = sorted(xs)
    return xs[min(len(xs) - 1, int(round(p / 100 * (len(xs) - 1))))]


def main():
    base, out, conc, n = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    chars = int(sys.argv[5]) if len(sys.argv) > 5 else 8000
    gen = int(sys.argv[6]) if len(sys.argv) > 6 else 256
    text = "".join(json.loads(x)["text"] for x in (HERE / "corpus/pages.jsonl").read_text().splitlines())
    rnd = random.Random(0)
    prompts = []
    for _ in range(n):
        s = rnd.randrange(0, len(text) - chars)
        prompts.append(text[s:s + chars])
    results, errors, lock = [], [], threading.Lock()
    todo = list(enumerate(prompts))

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
