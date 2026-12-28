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

SparkyAI is an ASU student assistant in Discord and on the web. It answers from ASU sources, remembers what a student tells it, and nudges them before deadlines. It is an unofficial student project, not affiliated with the university.

## Architecture

The engine runs the agent loop. [Platform](https://github.com/asusoda/platform) does search, live ASU queries and crawling. The engine keeps chats, memories, reminders and Canvas feed links in its own SQLite file.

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

- 9B rows: `Q4_K_M` GGUF on llama-server, one A100-80GB on ASU's Sol cluster, $2.19 an hour.
- Voyager rows: same engine and config against ASU's gateway, priced per token.
- "Tuned": prompt budget 10,500, capabilities 1,000, context 32,768 at two slots.

### How the model was fine-tuned

```mermaid
flowchart LR
    Q["319 synthetic questions"] --> T["teacher: Qwen3.5 397B<br/>through the real engine"]
    T --> G["Sparky graders<br/>keep only full passes"]
    G --> D["264 questions, 769 steps"]
    D --> L["LoRA r16 on Qwen3.5-9B<br/>3 epochs, 1.7 A100-hours"]
    L --> O["merged, GGUF Q4_K_M, 5.3 GiB"]
```

Pipeline in [`apps/finetune/`](apps/finetune/). Data and weights are not in the repo.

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

Answers cite the original public page. To exclude a site, open an issue on [Platform](https://github.com/asusoda/platform).

## Docs

- [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md): crate boundaries, traits, Platform stores, and invariants
- [docs/ROADMAP.md](docs/ROADMAP.md): the direction, and what is out of scope
- [docs/DEBUGGING.md](docs/DEBUGGING.md): follow one turn, and where to look for each symptom
- [#79 SparkyAI v1.0](https://github.com/theaisocietyasu/sparky/issues/79): what is built next, in order
- [How the code is written](docs/ARCHITECTURE.md#how-the-code-is-written): names, file order and functions

The 2024 to 2025 prototype is on [`archive/v1`](https://github.com/theaisocietyasu/sparky/tree/archive/v1), with a write-up in [docs/blog/sparkyai-v1.md](docs/blog/sparkyai-v1.md).

## Maintainer

Created and maintained by [@ashworks1706](https://github.com/ashworks1706). The repository is owned by [The AI Society at ASU](https://github.com/theaisocietyasu).

## License

[MIT](LICENSE)
