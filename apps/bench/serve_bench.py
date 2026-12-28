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
import time
import urllib.parse
from pathlib import Path

from common import CORPUS, percentile, print_summary, read_jsonl, run_clients

REQUEST_TIMEOUT_SECS = 600
DEFAULT_PROMPT_CHARS = 8000
DEFAULT_GEN_TOKENS = 256
ERRORS_SHOWN = 3


def main():
    base_url, out, concurrency, requests = sys.argv[1], sys.argv[2], int(sys.argv[3]), int(sys.argv[4])
    prompt_chars = int(sys.argv[5]) if len(sys.argv) > 5 else DEFAULT_PROMPT_CHARS
    gen_tokens = int(sys.argv[6]) if len(sys.argv) > 6 else DEFAULT_GEN_TOKENS

    def send(prompt):
        try:
            return measure_request(base_url, prompt, gen_tokens)
        except Exception as error:
            return {"error": repr(error)}

    started = time.monotonic()
    rows = run_clients(concurrency, cut_prompts(requests, prompt_chars), send)
    wall_secs = time.monotonic() - started

    errors = [row["error"] for row in rows if "error" in row]
    summary = {
        "concurrency": concurrency,
        "requests": requests,
        "ok": len(rows) - len(errors),
        "errors": len(errors),
        "error_samples": errors[:ERRORS_SHOWN],
        "prompt_chars": prompt_chars,
        "gen_tokens": gen_tokens,
        **summarize_samples([row for row in rows if "error" not in row], wall_secs),
    }
    Path(out).write_text(json.dumps(summary, indent=1))
    print_summary(summary, without="samples")


# fixed seed so every run gets the same prompts. but every prompt in a run is a different cut,
# otherwise the server caches the first one and all the others look magically fast.
def cut_prompts(count, chars):
    text = "".join(page["text"] for page in read_jsonl(CORPUS))
    rng = random.Random(0)
    prompts = []
    for _ in range(count):
        start = rng.randrange(0, len(text) - chars)
        prompts.append(text[start : start + chars])
    return prompts


def measure_request(base_url, prompt, gen_tokens):
    """One streamed answer: when the first token came, when the last one did, and how many there were."""
    url = urllib.parse.urlparse(base_url)
    connection = http.client.HTTPConnection(url.hostname, url.port, timeout=REQUEST_TIMEOUT_SECS)
    body = json.dumps(build_body(prompt, gen_tokens))
    started = time.monotonic()
    connection.request(
        "POST", url.path.rstrip("/") + "/chat/completions", body, {"Content-Type": "application/json"}
    )
    response = connection.getresponse()
    if response.status != 200:
        raise RuntimeError(f"status {response.status}: {response.read()[:200]!r}")
    first, usage, pieces = None, {}, 0
    for chunk in read_stream(response):
        usage = chunk.get("usage") or usage
        for choice in chunk.get("choices", []):
            if choice.get("delta", {}).get("content"):
                pieces += 1
                # the first piece with real text. some chunks before it only carry the role, those
                # dont count.
                if first is None:
                    first = time.monotonic()
    ended = time.monotonic()
    connection.close()
    completion_tokens = usage.get("completion_tokens", pieces)
    decode_tps = None
    if first and ended > first:
        # minus 1 because the first token belongs to ttft, we start the clock when it lands.
        decode_tps = (completion_tokens - 1) / (ended - first)
    return {
        "ttft_ms": (first - started) * 1000,
        "total_ms": (ended - started) * 1000,
        "prompt_tokens": usage.get("prompt_tokens"),
        "completion_tokens": completion_tokens,
        "decode_tps": decode_tps,
    }


def build_body(prompt, gen_tokens):
    system = "You are Sparky, an ASU student assistant. Answer from the passages.\n\n" + prompt
    return {
        "model": "bench",
        "stream": True,
        "max_tokens": gen_tokens,
        # ignore_eos = dont stop when youre done, keep going to max_tokens. why? if one request
        # writes 40 tokens and another 256, comparing their times means nothing. now everyone does
        # the same amount of work.
        "ignore_eos": True,
        "temperature": 0.6,
        "stream_options": {"include_usage": True},
        "chat_template_kwargs": {"enable_thinking": False},
        "messages": [
            {"role": "system", "content": system},
            {"role": "user", "content": "Summarize what these passages say about ASU."},
        ],
    }


def read_stream(response):
    """Every chunk of a streamed answer. Skips the empty lines and the [DONE] at the end."""
    for raw in response:
        line = raw.decode().strip()
        if line.startswith("data: ") and line != "data: [DONE]":
            yield json.loads(line.removeprefix("data: "))


def summarize_samples(samples, wall_secs):
    ttft_ms = [sample["ttft_ms"] for sample in samples]
    total_ms = [sample["total_ms"] for sample in samples]
    decode_tps = [sample["decode_tps"] for sample in samples if sample["decode_tps"]]
    prompt_tokens = [sample["prompt_tokens"] or 0 for sample in samples]
    return {
        "mean_prompt_tokens": statistics.mean(prompt_tokens) if samples else None,
        "wall_s": wall_secs,
        "ttft_ms_p50": percentile(ttft_ms, 50),
        "ttft_ms_p95": percentile(ttft_ms, 95),
        "total_ms_p50": percentile(total_ms, 50),
        "total_ms_p95": percentile(total_ms, 95),
        "decode_tps_per_request_p50": percentile(decode_tps, 50),
        "output_tps_aggregate": sum(sample["completion_tokens"] for sample in samples) / wall_secs,
        "samples": samples,
    }


if __name__ == "__main__":
    main()
