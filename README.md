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

## Evals


![Reply time per turn](docs/assets/evals/reply-time.svg)

![Cost per 1,000 turns](docs/assets/evals/cost.svg)

Measured on ASU's Sol cluster,`unsloth/Qwen3.5-9B-GGUF:Q4_K_M` on llama-server on one A100-SXM4-80GB. 
"Tuned" means a prompt budget of 10,500 tokens, a capabilities budget of 1,000, and a chat context of 32,768 at two slots. 


| Setup | Dev checks passed | Held-out checks passed | Median turn | p95 turn | Prompt tokens per turn |
| --- | --- | --- | --- | --- | --- |
| As shipped, Qwen3.5 9B | 64.3% (62.5 to 67.0) | 66.1% (63.8 to 67.2) | 2.7 s | 9.9 s | 22,187 |
| Tuned, Qwen3.5 9B | 76.8% (73.2 to 81.2) | 81.0% (79.3 to 82.8) | 2.2 s | 11.2 s | 14,997 |
| Tuned, Voyager `qwen35-27b` | 78.3% (76.8 to 79.5) | 83.9% (82.8 to 84.5) | 4.3 s | 24.7 s | 12,109 |
| Tuned, Voyager `qwen35-397b-a17b` | 81.0% (79.5 to 82.1) | 81.0% (79.3 to 82.8) | 9.3 s | 49.2 s | 12,560 |


## What is in the repo

| Path | Holds |
| --- | --- |
| `apps/engine/` | Rust: the agent loop, tools, policy, memory, tracing, and the HTTP API |
| `apps/discord/` | Rust: the Discord bot, an HTTP client of the engine |
| `apps/cli/` | Rust: a terminal console that runs and tails every unit |
| `apps/evals/` | Python: golden cases, scorers, and the baseline gate |
| `apps/web/` | Vite and React: the static site, web chat and memories pages |
| `deploy/` | Compose files, Dockerfiles, and model server config |
| `docs/` | `ARCHITECTURE.md` and `ROADMAP.md` |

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
