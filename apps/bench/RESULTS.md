# Results

Measured on 2026-12-16 at commit `5251fdd7` (main), rustc 1.100.1, llama.cpp `26c4f74`, on ASU's Sol cluster.
Every timed number is from 3 runs after a warm-up, shown as the median and the range of the 3. The per-run
numbers are in [`results/`](results/), with the per-request rows taken out to keep them small.

None of this is production traffic. The model is Qwen3-4B Q4_K_M on one GPU, Platform is a stub, and the questions
are written for the test.

## Machines

| Name | Hardware | Used for |
| --- | --- | --- |
| GPU node | NVIDIA A100-SXM4-80GB (driver 615.71.09), AMD EPYC 7413, 8 cores allotted | serving, eval, full turns |
| CPU node | AMD EPYC 7713, 16 cores allotted, shared with other jobs | build, tests, overhead with the stub model |

## Agent eval

`eval.py --split test`, 3 runs: 59 questions through `/chat`, each scored from the answer and its trace. Model
Qwen3-4B Q4_K_M on `llama-server --ctx-size 16384 --parallel 2` (the `just model` defaults), engine at the
`sparky.toml` defaults. `search` answers from `stubs/stub_platform.py` (BM25 over 27 Wikipedia pages about ASU).
Raw: `results/gpu-eval.jsonl`.

| Measure | Median (range) | Per run |
| --- | --- | --- |
| Task success, all 59 | 83.1% (83.1 to 83.1) | 49, 49, 49 of 59 |
| Fact questions answered correctly | 83.7% | 36, 36, 36 of 43 |
| Correct and in a search result (grounded) | 76.7% (74.4 to 79.1) | 33, 34, 32 of 43 |
| Unanswerable from the corpus, declined | 57.1% | 4, 4, 4 of 7 |
| Out of scope, declined | 100% | 5, 5, 5 of 5 |
| Expected tool chosen | 98.1% (92.6 to 98.1) | 53, 53, 50 of 54 |
| Tool calls that succeeded | 96.2% | 152 of 158; the 6 failures were `calculate` argument errors |
| Turn latency | p50 972 ms, p95 1,989 ms | 177 turns |
| Model calls per turn | 2.06 | 8,774 prompt and 116 completion tokens per turn |

The scorer is string matching, not an LLM judge. A hand check of run 1 agreed with it on 55 of 59 task-success
labels: it gave credit for one wrong original name of ASU, and missed three correct refusals that said "not
provided" or "did not provide" (hand-scored, run 1 is 51 of 59). Expected answers are in `questions.jsonl`, and
each one was checked against the corpus. Nine `dev` questions were used to tune the scorer and are not reported.

### The grounding check

`SPARKY_GROUNDING__ENABLED=false`, same 59 questions, 3 runs. Raw: `results/gpu-eval-nogrounding.jsonl`.

| Measure | Check on | Check off |
| --- | --- | --- |
| Task success | 49, 49, 49 of 59 | 50, 47, 47 of 59 |
| Fact questions answered with no tool call | 4 of 129 | 11 of 129 |
| Expected tool chosen | 53, 53, 50 of 54 | 49, 50, 49 of 54 |
| Turn latency p50 | 972 ms | 930 ms |

With the check off, more fact answers come from the model's memory without a search. Task success moves by at most
two questions a run, which is inside the run-to-run spread.

## Model serving

`serve_bench.py`: streamed completions straight to `llama-server`, 24 requests per level (48 for 8 slots), each a
1,955-token prompt and exactly 256 generated tokens. Raw: `results/gpu-serve-*.json`.

| Slots | At once | Time to first token p50 | Request p50 | Tokens/s per request | Tokens/s, all requests |
| --- | --- | --- | --- | --- | --- |
| 2 | 1 | 108 ms (107 to 305) | 1,800 ms | 151 | 141 (129 to 141) |
| 2 | 2 | 206 ms (200 to 208) | 2,228 ms | 127 | 231 (227 to 234) |
| 2 | 4 | 2,429 ms (2,371 to 2,449) | 4,471 ms | 126 | 229 (228 to 235) |
| 2 | 8 | 6,957 ms (6,701 to 6,998) | 8,999 ms | 125 | 228 (227 to 236) |
| 8 | 8 | 741 ms (649 to 773) | 4,158 ms | 75 | 493 (373 to 497) |
| 8 | 16 | 4,957 ms (4,936 to 4,971) | 8,350 ms | 75 | 492 (486 to 494) |

With 2 slots, a third request waits for a slot, so time to first token grows with the queue. 8 slots raise total
output to about 490 tokens/s and halve each request's speed. GPU memory in use: 4,201 MiB with 2 slots of 8,192
tokens, 8,065 MiB with 8.

## Full turns at once

`engine_load.py`: 32 turns per level from the eval questions, each from a new user, through the engine with the real
model. Raw: `results/gpu2-turns-*.json` (an earlier job with 24 turns per level, `results/gpu-turns-*.json`, agrees
within 0.1 turns/s).

| Model slots | At once | Turns/s | Turn p50 | Turn p95 |
| --- | --- | --- | --- | --- |
| 2 | 1 | 0.95 (0.94 to 0.96) | 923 ms | 1,623 ms |
| 2 | 4 | 1.08 (1.06 to 1.11) | 3,436 ms | 5,076 ms |
| 2 | 8 | 1.03 (1.01 to 1.05) | 6,920 ms | 11,093 ms |
| 2 | 16 | 1.04 (1.04 to 1.05) | 13,681 ms | 17,246 ms |
| 8 | 1 | 0.95 (0.93 to 0.96) | 994 ms | 1,580 ms |
| 8 | 4 | 1.13 (1.09 to 1.40) | 3,260 ms | 4,910 ms |
| 8 | 8 | 1.34 (1.29 to 1.35) | 5,157 ms | 8,726 ms |
| 8 | 16 | 1.20 (1.20 to 1.21) | 10,991 ms | 16,626 ms |

"Model slots" sets both `llama-server --parallel` and `SPARKY_AGENT__MODEL_SLOTS`, with 8,192 tokens of context per
slot. Every turn was answered. One GPU tops out near 1.0 turns/s with the shipped 2 slots and 1.3 with 8.

Estimated cost per 1,000 turns, est.: 1,000 turns / 1.08 turns/s = 926 s of one A100. At Lambda's listed $3.19 per
GPU-hour for an 80 GB A100 (lambda.com/pricing, 8-GPU instance, checked 2026-12-16) that is about $0.82. At 1.34 turns/s
with 8 slots, about $0.66. Both assume the GPU is busy the whole time.

## The engine's own overhead

A stub model (`stubs/stub_model.py`) answers at once, so the time left is the engine's. Raw: `results/overhead2-*`.

| Measure | Value | Workload |
| --- | --- | --- |
| Engine time per turn, from traces | p50 3 ms (3 to 3), p95 3 to 4 ms | 1 turn at a time, 300 turns x 3 |
| Same | p50 18 to 22 ms, p95 34 to 41 ms | 32 at once, 2,000 turns x 3 |
| Same | p50 104 to 119 ms, p95 153 to 163 ms | 128 at once, 2,000 turns x 3 |
| Turns/s, gates raised | 184 to 248 at 1, 560 to 591 at 8, 602 to 642 at 32, 619 to 665 at 128 | 0 errors |
| Two model calls and a search, stubs called straight | p50 4.55 ms, p95 6.29 ms | 500 x 1 |
| Cold start, exec to `/health/live` | median 144.5 ms (83 to 202) | 10 starts, 50 ms polling |
| Resident memory, idle | 17.3 MB | |
| Memory per turn in flight | about 295 KB (312 MB peak at 1,000 turns held open) | 100, 500, 1,000 turns held 20 s, all answered |
| Shipped gates (16 turns, 2 model slots), 64 at once | 112 of 256 answered, 144 got 503 "busy" after the 20 s queue wait | stub model 1 s per call |
| Trace files | about 8 KB per turn | 19,100 turns |

"Engine time" is a turn's duration minus its model calls and its slowest tool call per step. It grows with
concurrency; the cause is not measured here. The Python stubs share the node's cores with the engine, so turns/s is
a lower bound for the engine.

## Build and tests

| Measure | Value |
| --- | --- |
| Release build of `engine`, cold | 6 min 7 s, peak memory 3.74 GB (1 run, 16 cores) |
| `engine` binary, stripped | 48,109,536 bytes |
| `cargo test --workspace --locked` | 533 passed, 10 ignored, 0 failed; 4.70 s (4.59 to 4.92) once built |
| Rust lines in the workspace | 47,344 (engine 38,852, of which tests 14,719) |

## Found while measuring

- `.env.example` sets `SPARKY_CHAT_CTX=8192` with `SPARKY_CHAT_PARALLEL=2`. llama-server splits that into slots of
  4,096 tokens, and the engine refuses to boot: "one chat server slot holds 4096 tokens, but ... need 8174". The
  compose default of 16,384 boots. Raw: `results/gpu-envexample-boot.txt`.
- Six `calculate` calls failed on their arguments (for example a date function the tool does not have). The model
  then answered without it.

## Not measured

- Retrieval quality: search ranking lives in Platform, not in this repo.
- The live deployment: it runs on a hosted model API and its traffic is not load-tested.
- CI time: workflows are path-filtered, so their durations do not compare.
- Code coverage.
