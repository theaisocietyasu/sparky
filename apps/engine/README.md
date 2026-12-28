# apps/engine

The agent and the HTTP surface in front of it. One loop: assemble a prompt, call the model, run the tools it asks for, repeat until it answers or hits a limit.

```bash
just engine                         # needs .env; see CONTRIBUTING.md for the first run
cargo test -p engine                # unit tests
cargo test -p engine -- --ignored   # tests that need a container runtime
```

## Routes

| Route | Does |
|---|---|
| `POST /chat`, `/chat/stream` | one turn, whole or as server-sent events |
| `POST /confirm` | approves or refuses an action the policy held |
| `POST /conversation/reset` | ends the caller's conversations in a channel |
| `POST /memories/list`, `/memories/forget` | the caller's memories |
| `/canvas/feed`, `/canvas/feed/remove` | the caller's Canvas calendar feed link |
| `GET /notifications/outgoing`, `POST /notifications/sent` | reminders and nudges the bot sends as DMs |
| `/sandbox...` | sandbox containers and the `run_sandbox` switch |
| `/web/...` | web sign-in, home chat, chats and threads, reminders, notifications, nudge settings and nudge thumbs |
| `/admin/...` | traces, tools, sources, limits, guardrails, instructions, approvals |
| `GET /health/live`, `/health/ready` | up; `{"platform":bool,"model":bool}`, 503 until both are true |

Bot routes need the bearer `SPARKY_ENGINE__SERVICE_TOKEN`. `/web` and `/admin` use the web session. An unreachable model is not a crash: `/health/ready` reports `model:false` and `/chat` answers 502.

## Layout

```
src/core/       config, telemetry, types, traits, tests. Imports nothing else in the crate.
src/runtime/    harness (loop, prompt assembly, safety, compaction, tracing),
                model (Rig client, slot limit),
                tools: knowledge/ (search, page, papers, wiki), account/ (memory, reminders, settings,
                chats, canvas, upcoming), calculate, mcp, sandbox,
                nudge (the background loop and its rules)
src/stores/     sqlite/: conversations, memories, confirmations, reminders, nudges, canvas, backups, prune;
                platform/: knowledge search, live queries and saved pages over the Platform HTTP API
src/routes/     axum handlers
src/wiring/     builds every adapter from config and composes them; the boot checks live here
```

`runtime::harness`, `runtime::model`, `runtime::tools`, `runtime::nudge` and `stores` each import only `core`.

## The loop

```mermaid
flowchart LR
    L["load history and memory"] --> M["model call"]
    M --> G["guardrail"]
    G -->|tool calls| P["Policy"]
    P -->|allow| R["run tools"]
    R --> M
    P -->|confirm| H(["held for approval"])
    G -->|answer| A(["answer"])
```

`Agent::run` in `runtime/harness/agent/`. Stops on an answer, a confirmation, `agent.max_steps`, the deadline, or cancel.

Tools: `search` (from Platform), `read_page`, `calculate`, `search_chats`, `remember`, `forget_memory`, `remind`, `cancel_reminder`, `settings`, `disconnect`, `upcoming`, `canvas_deadlines`, `run_sandbox`, `search_papers`, `wikipedia_lookup`, Platform MCP tools, and configured MCP servers. Each has a `RiskClass`.

## Nudges

`runtime/nudge/` checks active students every `nudges.tick_secs` and sends what is due as a notification. The bot DMs it and it lands in the student's home chat. Kinds and limits are in [ARCHITECTURE.md](../../docs/ARCHITECTURE.md#nudges).

## Configuration

- `sparky.toml` holds every setting. `.env` holds secrets and URLs, including `SPARKY_PLATFORM__URL` and `SPARKY_PLATFORM__TOKEN`.
- `Config::validate` rejects bad combinations at boot.
- `wiring/` adds live checks: prompt fits one model slot, capabilities fit their budget, Platform offers `search`, the sandbox runtime exists.
