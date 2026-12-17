<p align="center">
  <img src="apps/web/public/brand/sparkyai-logo.png" alt="SparkyAI dragon logo" width="160">
</p>

<h3 align="center">SparkyAI</h3>

<p align="center">
  <a href="docs/ARCHITECTURE.md">Architecture</a> |
  <a href="docs/ROADMAP.md">Roadmap</a> |
  <a href="https://github.com/theaisocietyasu/sparky/issues/79">v1.0 issues</a> |
  <a href="deploy/README.md">Setup</a>
</p>

<p align="center">
  <a href="https://github.com/theaisocietyasu/sparky/stargazers"><img src="https://img.shields.io/github/stars/theaisocietyasu/sparky?style=social" alt="GitHub stars"></a>
  <a href="https://github.com/theaisocietyasu/sparky/forks"><img src="https://img.shields.io/github/forks/theaisocietyasu/sparky?style=social" alt="GitHub forks"></a>
</p>

SparkyAI is an assistant for Arizona State University students in Discord and on the web: a Rust agent engine, a Discord bot, a web app, a developer console, and evals. It answers from ASU knowledge, remembers what a student tells it, searches their earlier chats, and nudges them ahead of deadlines and events. It is an unofficial, open-source student project and is not affiliated with the university.

## Architecture

The engine runs its own agent loop and calls its tools itself. Knowledge search, live ASU queries, the Sun Devil Central clubs and events, and account linking come from [Platform](https://github.com/asusoda/platform), a separate service, over its HTTP API and its MCP tools. Platform crawls ASU pages and runs web search. The engine keeps conversations (with a full-text index for `search_chats`), memories, confirmations, reminders, nudges and each student's sealed Canvas calendar feed link in its own SQLite file, and reads Canvas due dates from that feed. A background loop turns those into nudges the bot DMs and that land in the student's home chat on the web.

```mermaid
flowchart LR
    U["Student"] --> DC["Discord"]
    DC --> BOT["discord bot"]
    BOT -->|"HTTP and SSE"| ENG["engine"]
    ENG -->|"chat"| LLM["llama-server or another OpenAI-compatible API"]
    ENG --> API["Platform HTTP API"]
    ENG -.-> PMCP["Platform MCP tools"]
    API --> ASU["ASU sites and APIs"]
```

[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) has the details.

## Evals

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/evals/eval-tradeoff-dark.svg">
  <img alt="Held-out pass rate vs. median latency per turn" src="docs/assets/evals/eval-tradeoff-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/evals/eval-pass-rate-dark.svg">
  <img alt="Eval checks passed per setup, dev and held-out" src="docs/assets/evals/eval-pass-rate-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/evals/reply-time-dark.svg">
  <img alt="Reply time per turn" src="docs/assets/evals/reply-time-light.svg">
</picture>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/assets/evals/cost-dark.svg">
  <img alt="Cost per 1,000 turns" src="docs/assets/evals/cost-light.svg">
</picture>

Measured on ASU's Sol cluster. The 9B rows run as a `Q4_K_M` GGUF on llama-server on one A100-SXM4-80GB. The Voyager rows use the same engine and config against ASU's gateway.
"Tuned" means a prompt budget of 10,500 tokens, a capabilities budget of 1,000, and a chat context of 32,768 at two slots. The fine-tuned row uses the same config.
Cost on the own GPU is held-out wall time on one A100 at $2.19 an hour. Cost on Voyager is the gateway's listed price per token.

### How the model was fine-tuned

We wrote 319 synthetic student questions (379 turns) about courses, campuses, dining, shuttles, memory, dates and refusals. A stronger teacher, Qwen3.5 397B on ASU's Voyager gateway, answered each one through the real Sparky engine. Sparky's own eval graders scored every answer, and only answers that passed every check were kept: 264 questions and 769 model steps. We trained a LoRA (rank 16) on Qwen3.5-9B for 3 epochs on those steps, merged it, and quantized it to GGUF `Q4_K_M` (5.3 GiB). Training, merge and export took 1.7 A100 GPU-hours. The pipeline is in [`apps/finetune/`](apps/finetune/). The training data and the weights are not in this repository.

## What is in the repo

| Path | Holds |
| --- | --- |
| `apps/engine/` | Rust: the agent loop, tools, policy, memory, tracing, and the HTTP API |
| `apps/discord/` | Rust: the Discord bot, an HTTP client of the engine |
| `apps/cli/` | Rust: a terminal console that runs and tails every unit |
| `apps/evals/` | Python: golden cases, scorers, and the baseline gate |
| `apps/finetune/` | Python and Slurm: synthetic cases, teacher rollouts, LoRA training, and GGUF export |
| `apps/web/` | Vite and React: the static site, web chat and memories pages |
| `deploy/` | Compose files, Dockerfiles, and model server config |
| `docs/` | `ARCHITECTURE.md` and `ROADMAP.md` |


## Run it

Needs [just](https://just.systems), Rust, uv, Docker, a model server, a running Platform with a machine token, and a Discord bot token and guild id in `.env`.

```bash
just bootstrap    # .env from .env.example, git hook, dependencies
# In .env set SPARKY_PLATFORM__URL, SPARKY_PLATFORM__TOKEN and SPARKY_PLATFORM__MCP_URL.
# sparky.toml lists the scopes the token needs.
just model        # llama-server chat and embed on CUDA; just model-cpu without a GPU
just engine
just discord
```

`just up` starts the engine, the bot, and the sandbox runtime in compose. `just` alone lists every recipe, and [deploy/README.md](deploy/README.md) covers deployment.

## Data and etiquette

Platform fetches the public ASU pages SparkyAI answers from, and SparkyAI cites the original page. To have a site excluded, open an issue on [Platform](https://github.com/asusoda/platform).

## Docs

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): crate boundaries, traits, Platform stores, and invariants
- [docs/ROADMAP.md](docs/ROADMAP.md): the direction, and what is out of scope
- [docs/DEBUGGING.md](docs/DEBUGGING.md): follow one turn, and where to look for each symptom
- [#79 SparkyAI v1.0](https://github.com/theaisocietyasu/sparky/issues/79): what is built next, in order
- [AGENTS.md](AGENTS.md): commands and rules for contributors and coding agents

The 2024 to 2025 prototype is on [`archive/v1`](https://github.com/theaisocietyasu/sparky/tree/archive/v1), with a write-up in [docs/blog/sparkyai-v1.md](docs/blog/sparkyai-v1.md).

## Maintainer

Created and maintained by [@ashworks1706](https://github.com/ashworks1706). The repository is owned by [The AI Society at ASU](https://github.com/theaisocietyasu).

## License

[MIT](LICENSE)
