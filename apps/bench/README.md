# Benchmarks

Measures the engine at a pinned commit on ASU's Sol cluster: an eval through the real agent loop, model serving
on a GPU, and the engine's own overhead with stub servers. Results and how each number was taken are in
[RESULTS.md](RESULTS.md).

```mermaid
flowchart LR
    E["eval.py, engine_load.py"] -->|"POST /chat"| ENG["engine (release build)"]
    ENG -->|"chat completions"| M["llama-server, Qwen3-4B Q4_K_M<br/>or stub_model.py"]
    ENG -->|"/api/tools/search"| P["stub_platform.py<br/>BM25 over corpus/pages.jsonl"]
    S["serve_bench.py"] -->|"streamed completions"| M
```

The engine needs Platform to boot. `stubs/stub_platform.py` serves the four routes the engine calls, with
Platform's search tool description and schema, and answers search with BM25 over a fixed corpus: 27 English
Wikipedia articles about ASU, pinned by revision id (`fetch_corpus.py`). It is not Platform's hybrid retrieval.

## Files

| File | What it does |
| --- | --- |
| `questions.jsonl` | 68 questions: 50 facts in the corpus, 8 the corpus cannot answer, 6 to decline, 2 chat, 2 arithmetic. `split` is `dev` (9, used to tune the scorer) or `test` (59, reported) |
| `eval.py` | Sends each question to `/chat`, reads its JSONL trace, scores it |
| `summarize.py` | Rates per run on the test split, median and range |
| `serve_bench.py` | Load test of the model server: time to first token, latency, tokens per second |
| `engine_load.py` | Concurrent turns through the engine, with its resident memory |
| `common.py` | What the scripts share: jsonl files, one JSON request, percentiles, a pool of clients |
| `stubs/` | `stub_model.py` and `stub_platform.py`, with their small HTTP server (`json_server.py`) and the search (`bm25.py`) |
| `stub_chain.py`, `trace_overhead.py` | The engine's own time per turn with the stub model |
| `sol/*.sbatch` | The Sol jobs that produced RESULTS.md |

## Rerun on Sol

On a login node, fetch everything once:

```bash
B=/scratch/$USER/bench-sparky
git clone https://github.com/theaisocietyasu/sparky $B/repo && cd $B/repo && git checkout benchmarks
# Rust: install rustup into /tmp, then copy it to $B/rust (BeeGFS refuses rustup's renames)
source apps/bench/sol/env.sh && cargo fetch --locked
git clone --depth 1 https://github.com/ggml-org/llama.cpp $B/llama.cpp
curl -L -o $B/models/Qwen3-4B-Q4_K_M.gguf \
  https://huggingface.co/Qwen/Qwen3-4B-GGUF/resolve/main/Qwen3-4B-Q4_K_M.gguf
uv python install 3.12   # with UV_PYTHON_INSTALL_DIR=$B/python
```

Then submit, in order:

```bash
sbatch apps/bench/sol/build.sbatch       # engine release build, test suite x3, llama-server with CUDA
sbatch apps/bench/sol/overhead.sbatch    # cold start, stub-model load, memory per turn, shipped gates
sbatch apps/bench/sol/overhead2.sbatch   # load again with the stub backlog raised, engine time from traces
sbatch apps/bench/sol/gpu.sbatch         # serving load test, eval x3, turns at once, grounding ablation
sbatch apps/bench/sol/gpu2.sbatch        # turns at once with 2 and with 8 model slots
python3 apps/bench/summarize.py $B/results/gpu-*/eval.jsonl
```

The eval turns off the tools that reach the internet (`read_page`, `wikipedia_lookup`, `search_papers`), the
sandbox, Canvas and nudges, so `search` over the corpus is the only source of facts.
