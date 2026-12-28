# Fine-tune

Builds Sparky's model: a LoRA fine-tune of `Qwen/Qwen3.5-9B`, merged and quantized to a GGUF `Q4_K_M` for llama-server. Results are in the root [README](../../README.md#evals).

```mermaid
flowchart LR
    G["generate_synth_cases.py"] -->|"synthetic cases"| R["sol/rollout_teacher.sbatch<br/>engine + teacher_proxy.py"]
    R -->|"logged requests, graded reports"| D["build_sft_dataset.py<br/>keep cases that pass every grader"]
    D -->|"SFT steps"| T["sol/train_and_export.sbatch<br/>train_lora.py, merge, GGUF Q4_K_M"]
    T --> E["sol/eval_ft.sbatch<br/>dev and held-out, 3 runs"]
```

## Files

| File | What it does |
| --- | --- |
| `generate_synth_cases.py` | Writes the synthetic student cases in the eval case format |
| `synth_cases/` | The cases, one file per thing to learn: pages, personal memory, conversation, calculate, search, clarify, refuse, voice. No prompt shares a 6-word run with a dev or held-out case |
| `teacher_proxy.py` | OpenAI-compatible proxy between the engine and the teacher. Logs each request and response; never logs the key. `chat_stream.py` joins a streamed answer |
| `teacher_hint.txt` | Rubric added to the teacher's system prompt on the second pass only. The logged prompt stays the production one |
| `build_sft_dataset.py` | Keeps the cases that pass every Sparky grader, drops hand-back phrases and repeated calls, writes SFT steps. `chat_messages.py` shapes the messages for the chat template |
| `train_lora.py` | LoRA training with loss on assistant tokens only, then merge. `sft_examples.py` makes the token ids and labels |
| `sol/setup.sbatch` | Training venv, base weights, `llama-quantize` |
| `sol/rollout_teacher.sbatch` | One rollout shard on a CPU node |
| `sol/train_and_export.sbatch` | Train, merge, convert to GGUF, quantize, smoke test in llama-server |
| `sol/eval_ft.sbatch` | The evals against a GGUF |

## Environment

| Variable | Holds |
| --- | --- |
| `SPARKY_REPO` | A sparky checkout |
| `SPARKY_BENCH_DIR` | The engine build, llama.cpp, llama-server, the recorded Platform and `evalrun/cfg.env` |
| `SPARKY_FT_DIR` | Venv, Hugging Face cache, data, models and results |
| `TEACHER_BASE_URL`, `TEACHER_API_KEY` | The teacher's OpenAI-compatible endpoint, for rollouts only |

The jobs target ASU's Sol cluster (`htc` partition, A100). Data files and weights are not in the repository.
