# Architecture

SparkyAI is a Discord and web assistant for ASU students. It answers from public ASU sources, remembers what a student tells it, and holds risky actions for approval.

Work order is in [#79](https://github.com/theaisocietyasu/sparky/issues/79). Scope is in [ROADMAP.md](ROADMAP.md).

## Stack

| Layer | Choice | Where |
|---|---|---|
| Engine, Discord bot, console | tokio, axum, serenity, ratatui, serde, thiserror, figment | `apps/engine`, `apps/discord`, `apps/cli` |
| Model and embed clients | Rig (`rig-core`) OpenAI-compatible client | `apps/engine/src/runtime/model/rig_openai/` |
| MCP | `rmcp` | `apps/engine/src/runtime/tools/mcp/` |
| Conversations, memories, confirmations | one SQLite file through `sqlx`, engine only | `apps/engine/src/stores/sqlite/` |
| Knowledge, live ASU queries | Platform HTTP API and MCP | [asusoda/platform](https://github.com/asusoda/platform) |
| Web | Vite, React, TypeScript, shadcn | `apps/web` |
| Fine-tuning | outside this repo | [loupe](https://github.com/ashworks1706/loupe) |
| Evals | golden cases, baseline gate | `apps/evals` |
| Chat model | Qwen3 GGUF on `llama-server` | compose service `chat`, profile `model` |
| Embeddings for Platform | Qwen3-Embedding-0.6B, 1024 dims; the engine does not call it | compose service `embed`, profile `model` |
| Observability | OpenTelemetry spans to Phoenix, JSONL traces under `.sparky/` | profiles `phoenix`, `metrics` |
| Config | `sparky.toml`, then `SPARKY_*` env vars | `sparky.toml`, `.env.example` |
| Build, gate | `just`, pre-commit hook, CI | `justfile`, `.githooks`, `.github/workflows` |
| Deploy | Docker Compose with GHCR images, or one RunPod pod (sandbox as WebAssembly) | `deploy/` |

## Rules

- Open models only, behind an OpenAI-compatible `llama-server`.
- Facts come from Platform search or a page the agent read, never from model weights.
- Platform crawls, indexes and searches. The engine never fetches a page for the index.
- The engine owns one SQLite file. Every other store is the Platform HTTP API.
- Every request carries its own `RequestContext`. No global mutable state.
- Every replaceable dependency is a trait in `core/traits` with a test double in `core/tests/support`.
- Provider JSON never leaves `runtime/model`.
- Model output is never written back as search evidence.
- An action at or above `policy.confirm_from` waits for the caller's approval.
- Credentials, cookies and authenticated page content never enter the index, memory or traces.

## Layout

```
apps/
  engine/     Rust. The agent, its HTTP API, the store adapters.
    src/core/     config, telemetry, types, traits, tests
    src/runtime/  harness (loop, prompt, memory, safety, compaction, trace), model, tools
    src/stores/   platform/ (HTTP client), sqlite/ (local store)
    src/routes/   chat, conversation, memories, canvas, notifications, sandbox, web, home, admin, health; gate/ checks who asks
    src/wiring/   builds every dependency from config
  discord/    Rust. serenity bot, HTTP client of the engine. Never links it.
  cli/        Rust. `sparky` developer console.
  evals/      Python. Evals with a baseline gate.
  web/        Vite and React chat and admin UI.
deploy/       compose, Dockerfiles, inference, monitoring, sandbox, runpod
docs/         this file, ROADMAP.md, DEBUGGING.md
.sparky/      ignored local state: traces, logs, eval reports
```

Every app has a `core/` (config, telemetry, types, traits, tests). Domain modules import from `core`, never the other way. ASU sources such as the library or events are not in this repo: Platform owns them, and `search` takes the list from it.

## System context

```mermaid
flowchart LR
    U["Student or moderator"] --> DC["Discord"]
    U --> WEB["web app"]
    DEV["Developer"] --> CLI["sparky console"]

    subgraph apps ["apps"]
        BOT["discord"]
        ENG["engine"]
    end

    DC --> BOT
    BOT -->|"HTTP and SSE"| ENG
    WEB -->|"session cookie"| ENG
    CLI -->|"just, docker compose"| apps

    ENG -->|"completions"| CHAT["llama-server chat"]
    ENG <-->|"search, saved pages"| PLAT["Platform HTTP API"]
    ENG -.->|"platform tools"| PMCP["Platform MCP"]
    ENG -.->|"run_sandbox"| SBX["sandboxd"]
    ENG -.->|"Canvas feed, Semantic Scholar, MediaWiki"| EXT["other hosts"]

    PLAT --> SITES["ASU sites and APIs"]
    BOT -->|"spans"| OBS["Phoenix"]
    ENG -->|"spans"| OBS
```

- Every route except health and `/web/*` needs the bearer token `SPARKY_ENGINE__SERVICE_TOKEN` or a web session cookie.
- Routes that carry a user apply `http.rate_limit_per_min`.
- Sandbox routes (`GET /sandbox`, `DELETE /sandbox/{name}`, `POST /sandbox/enabled`) take the token only. The console uses them.

### Web sign-in

```mermaid
sequenceDiagram
    participant B as Browser
    participant E as engine
    participant D as Discord
    B->>E: GET /web/login
    E->>D: redirect, scopes identify guilds
    D->>E: GET /web/callback with code
    E->>E: guild member? admin gets first write role
    E-->>B: sealed session cookie
    B->>E: /chat/stream with cookie
```

- The cookie is XChaCha20-Poly1305 sealed under `SPARKY_WEB__SESSION_KEY`, `HttpOnly; Secure; SameSite=None`, valid `web.session_hours`.
- A cookie counts only when `Origin` is `SPARKY_WEB__SITE_URL` (or `Sec-Fetch-Site: same-origin`). That replaces a CSRF token.
- On Vercel, `apps/web/api/engine.ts` proxies the engine under `/api/engine`, so the cookie is first-party.
- With a session, the engine takes user, roles and tenant from the cookie and runs the turn as private on channel `web`.
- Web-only routes: `/web/home`, `/web/conversations[/{id}]`, `/web/notifications`, `/web/reminders`, `/web/nudges`.

### Admin

`/admin/*` (`routes/admin/`) takes the token or a session with the first `policy.write_roles` role.

| Route | Does |
|---|---|
| `GET /admin/tools`, `POST /admin/tools/{name}` | list tools, switch one on or off |
| `GET`/`PUT /admin/instructions` | read or replace the system instructions |
| `GET /admin/history`, `POST /admin/rollback/{id}` | change log (`admin_changes`), restore a row |
| `GET /admin/approvals`, `POST .../{token}/deny` | held actions |
| `GET /admin/traces[/{id}]` | recent traces with Phoenix links; 501 when tracing is off |
| `GET /admin/limits`, `/guardrails`, `/sources` | read-only settings and Platform sources |

The newest change row per key wins and is applied at boot. Authenticated tool results are masked in traces, so moderators never see a student's Canvas data.

## Inside engine

```mermaid
flowchart TD
    ROUTES["routes and wiring"]
    HARNESS["runtime::harness<br/>loop, prompt, safety, compact, trace"]
    MODEL["runtime::model<br/>rig_openai, limit, props"]
    TOOLS["runtime::tools<br/>search, canvas, papers, wiki, files, mcp, sandbox"]
    STORES["stores<br/>platform, sqlite"]
    CORE["core<br/>config, telemetry, types, traits, tests"]

    ROUTES --> HARNESS & MODEL & TOOLS & STORES & CORE
    HARNESS --> CORE
    MODEL --> CORE
    TOOLS --> CORE
    STORES --> CORE
```

- `core` imports nothing else. `routes` and `wiring` compose the rest.
- `scripts/check-deps.sh` stops the three Rust apps from depending on each other.
- Domain names repeat across `core/types`, `core/traits`, `core/tests`, `runtime` and `stores`.
- `runtime::model::limit` caps model calls at `agent.model_slots` (match `llama-server --parallel`). A call waits `agent.model_queue_wait_secs`, then fails as busy.

## Platform stores

Needs `SPARKY_PLATFORM__URL` and `SPARKY_PLATFORM__TOKEN`. The token picks the org, so no `tenant_id` is sent. One engine serves one guild.

| Store | Platform call |
|---|---|
| `Discovery` | `POST /api/knowledge/discovered` with a URL `read_page` read |
| `SourceQueries` | `GET /api/tools` for the search schema, `POST /api/tools/search` per call, `GET /api/asu/queries` for admin |
| readiness `Probe` | `GET /health` |

Token scopes: `knowledge:read`, `knowledge:discover`, `asu:read`.

With `platform.mcp_url` set, the engine also registers Platform MCP tools as `platform_<name>`:

- Risk comes from MCP hints: `readOnlyHint` is `ReadPublic`, `destructiveHint` is `Destructive`, anything else is `ExternalWrite`.
- The model never sees the `confirm` argument. The engine sends `confirm=true` after policy approval.
- `platform.mcp_skip` (default `batch`, `search`, `modules.`) is not registered.
- `platform.mcp_private` tools return one member's own data. They run only in a DM and the engine fills `discord_id` with the caller.

## Local store

`stores/sqlite/` holds conversations, memories, confirmations, Canvas feeds, reminders, nudges and admin changes in one file (`store.path`). Migrations in `apps/engine/migrations/` run at boot.

- Every row has `tenant_id` and `user_id`, bound from `RequestContext` on every query.
- Sensitive memories and feed links are sealed under `SPARKY_MEMORY__KEY`.
- A confirmation claim is one `UPDATE ... RETURNING`, so it runs once.
- Backups: `VACUUM INTO` every `store.backup_every_hours`, keep `store.backups_kept`.
- Pruning every `store.prune_every_hours`: expired memories, old confirmations, and idle conversations when `store.conversation_idle_days` > 0.

## Types and traits

```rust
pub struct RequestContext {
    pub request_id: Uuid,
    pub tenant_id: String,
    pub user_id: String,
    pub roles: Vec<String>,
    pub conversation_id: Uuid,
    pub visibility: Visibility,        // public when others can read the answer
    pub deadline: Instant,
    pub cancel: CancellationToken,
    pub progress: Option<UnboundedSender<Progress>>,
}
```

Citations come from the pages tools returned (`Answer.sources`), never from generated text.

The main traits, all in `core/traits`:

```rust
trait ModelProvider { async fn generate(..); async fn stream(..); }
trait Tool { fn definition(&self) -> ToolDefinition; async fn call(..); }
trait SourceQueries { async fn sources(..); async fn spec(..); async fn search(..); }
trait ConversationStore { ensure, owns, load, append, latest, end }
trait MemoryStore { recall, remember, forget, forget_all }
trait Policy { async fn authorize(..) -> Decision; } // Allow | Deny | Confirm
trait Guardrail { async fn check(..) -> Verdict; }
trait TraceSink { fn emit(..); }
```

Others follow the same pattern: `Compactor`, `ConfirmationStore`, `Sandbox`, `FileSource`, `Probe`.

## Request lifecycle

```mermaid
sequenceDiagram
    actor U as Student
    participant B as discord
    participant E as engine
    participant P as Platform
    participant M as llama-server

    U->>B: mention, thread reply, or DM
    B->>B: roles, destination, visibility
    B->>E: POST /chat/stream (token, traceparent)
    E->>E: load conversation and recent turns
    opt history over budget
        E->>M: compact oldest turns
    end
    E->>E: recall memory (private turns only)
    loop one step per model call
        E->>M: streamed completion with tool schemas
        M-->>E: reasoning, text, tool calls
        E-->>B: SSE progress and draft
        opt search
            E->>P: search
            P-->>E: stored pages, live page, or nothing
        end
    end
    E->>E: append turns
    E-->>B: SSE answer, done
    B->>U: card with answer, sources, memories
```

- A conversation is continued by id, or by `continue_channel`, or a new one starts.
- Nothing is looked up before the first model call. The model decides when to search.
- A turn that answers after a failed tool, with `run_sandbox` untried, is handed back once.
- A turn that answers with no tool goes through a grounding check (`[grounding]`). If the answer needs facts, it goes back once to search.
- `AwaitingConfirmation` returns a token. `POST /confirm` runs the held action and resumes.
- Tool calls and results are not stored in history.

## Prompt assembly

```mermaid
flowchart LR
    A["system, role, date"] --> B["capabilities"] --> C["memory"] --> D["history, newest first"] --> E["input and this request's tool turns"]
```

- Each section has a budget in `agent.*_budget_tokens`. Tool schemas are charged first.
- System prompt, input and this request's tool exchange are never dropped.
- Oversized tool results are cut, smallest first, with `prompt.result_cut_line`.
- Token counts are estimates from `agent.chars_per_token`.

## Agent loop

```mermaid
flowchart TD
    TOP(["next step"]) --> LIMIT{"cancelled, past deadline,<br/>or max_steps?"}
    LIMIT -->|yes| STOP(["Cancelled, Deadline, or StepLimit"])
    LIMIT -->|no| ASM["assemble prompt"]
    ASM --> THINK{"think?"}
    THINK --> CALL["model call"]
    CALL --> RELAY["stream thinking line and draft"]
    RELAY --> SPENT{"thought but no output?"}
    SPENT -->|yes| PLAIN["retry without thinking"]
    SPENT -->|no| GUARD
    PLAIN --> GUARD{"guardrail passes?"}
    GUARD -->|no| BLOCKED(["Blocked"])
    GUARD -->|yes| CALLS{"tool calls?"}
    CALLS -->|no| ANSWER(["Answered"])
    CALLS -->|yes| POLICY{"Policy per call"}
    POLICY -->|Confirm| HOLD(["AwaitingConfirmation"])
    POLICY -->|"Deny or unknown"| FEED
    POLICY -->|Allow| REPEAT{"repeat call?"}
    REPEAT -->|"some new"| EXEC["run with timeouts, parallel unless sequential"]
    REPEAT -->|"all repeats"| FORCE["force answer next step"]
    REPEAT -->|"again"| STALLED(["Stalled"])
    EXEC --> FEED["append results"]
    FEED --> TOP
    FORCE --> TOP
```

- **Thinking.** `agent.thinking` is `on`, `off` or `auto`. In `auto`, by default only a step after a failed or empty tool call thinks. Sub-agents never think.
- **Streaming.** The answer goes out as sentence-sized drafts. Each draft passes the guardrail. A draft is withdrawn if the step ends in tool calls or fails.
- **Guardrail.** Blocks denied phrases, empty and over-length answers. Replaces tool names that leak into an answer with `guardrail.redaction`.
- **Tool errors** go back to the model as the tool result.
- **Model errors.** Transport, 5xx and 429 retry up to `agent.max_model_retries`. Timeout ends as `Deadline`.
- A turn stops gathering at the last step, at `agent.max_tool_calls`, or `agent.answer_reserve_secs` before the deadline.

## Sub-agents

A `Task` is one model call, no tools, no thinking, typed result.

| Agent | When | Writes |
|---|---|---|
| Sparky (the loop) | every request | the turn |
| Chat | history over budget | one compacted turn |
| Home router | message in home with `home.threads` on | HOME or THREAD |

## Capabilities

`agent::prompt::capability` renders one `<capabilities>` list.

| Kind | Run by | Risk |
|---|---|---|
| `tool` | built-in `Tool` | declared per tool |
| `mcp` | remote MCP server | server entry, else derived from the name |

Boot fails when capabilities exceed their budget, schemas exceed half the prompt budget, or the prompt does not fit one `llama-server` slot.

### Sandbox

```mermaid
flowchart LR
    E["engine"] -->|"run_sandbox"| R{"sandbox.runtime"}
    R -->|docker| C["container<br/>read-only root, non-root,<br/>noexec /tmp, limits"]
    R -->|wasm| W["child process<br/>bash.webc, python, coreutils<br/>/work only, no network"]
    C -->|"egress on"| PX["squid proxy<br/>80/443, no private IPs"]
    C -->|"egress off"| NONE["--network none"]
```

- Image: `deploy/docker/sandbox.Dockerfile` (python data and document libs, pdftotext, tesseract, jq, ripgrep, sqlite3).
- Sessions reuse a container named from a hash of tenant and user. Limits: `sandbox.max_sessions`, `max_sessions_total`, `max_running`, `session_idle_secs`.
- Every container carries the `sparky.sandbox` label. `just sandbox-down` removes them.
- WebAssembly runs on RunPod, where containers cannot start. Packages are pinned by sha256 in `deploy/wasm/packages.txt`.
- A tool result over `agent.tool_result_to_file_chars` is written to the workspace and replaced by its head and path.

### Resource limits

| What | Bound |
|---|---|
| Turns in flight | `agent.max_turns`, then 503 after `agent.turn_queue_wait_secs` |
| Model calls | `agent.model_slots` |
| Sandbox | `sandbox.max_sessions`, `max_sessions_total`, `max_running`, `memory`, `workspace_mb` |
| Attachments | `agent.max_files` of `agent.max_file_bytes` |
| Live results | `query.timeout_secs` |
| Containers | `mem_limit` per compose service, `SPARKY_MEM_<SERVICE>` |
| Store | `store.max_connections`, `store.busy_timeout_ms` |
| Memories | `memory.max_per_user`, `memory.max_chars` |
| Traces | `trace.retention_hours`, `trace.max_file_bytes` |

### Attached files

```mermaid
flowchart LR
    F["file from Discord or web"] --> U["uploads.rs<br/>download or decode"]
    U -->|sandbox| S["write to session, convert to .txt<br/>pdftotext, tesseract, docx, xlsx"]
    U -->|no sandbox| I["read.rs in engine<br/>pdf-extract, UTF-8 text"]
    S --> P["prompt.upload_line<br/>preview and best passages"]
    I --> P
```

Downloads use HTTPS only, hosts in `agent.file_hosts`, no redirects, byte cap while streaming.

## Compaction

With `compaction.enabled`, history over `agent.history_budget_tokens` is summarized:

- Keep the newest turns within `compaction.keep_share`, starting on a user turn.
- The Chat agent replaces everything older with one `summary` turn that records `covers` (last replaced `seq`).
- Replaced turns stay stored. A failed compaction falls back to trimming.
- A summary is never search evidence.

## Memory

| Kind | Content | Where |
|---|---|---|
| Working | the current request | not stored |
| Conversation | questions and answers | engine store |
| Fact, preference, task | one line a student said about themselves | engine store, via `remember` |

- The model calls `remember` and `forget_memory` in the normal loop. Both are private and need `memory.tools` on.
- `memory.refuse_terms` blocks a memory. `memory.sensitive_terms` seals it.
- Recall: tasks due within `memory.task_soon_days` first, then newest first, until `agent.memory_budget_tokens`.
- Public turns recall nothing and get no private tools.
- Prompt rules added in private turns: `memory_rules`, `discovery_rules`, `proactive_rules`, `onboarding_rules` (until `prompt.onboarded_at` memories), `widget_rules` (web only, answer buttons).
- Students use `/memories` and `/forget <n>` or `/forget all`.

## Tool risk classes

| Class | Examples | Default |
|---|---|---|
| `ReadPublic` | `search` | run |
| `ReadAuthenticated` | `canvas_deadlines` | DM only, unless `policy.allow_authenticated_reads` |
| `PrepareWrite` | `run_sandbox`, `remember`, `forget_memory` | run |
| `ExternalWrite` | post, book, submit | `policy.write_roles`, then confirm |
| `Destructive` | delete, cancel | `policy.write_roles`, then confirm |
| `Forbidden` | another user's session | deny |

- Defaults: write roles `["MANAGE_GUILD"]`, confirm from `external_write`.
- A tool with `private` set is never offered in a public turn.
- A confirmation is bound to a hash of the exact arguments, single use, owned by the caller, and expires after `agent.confirmation_ttl_secs`.

## Student tools

| Tool | Does | Risk |
|---|---|---|
| `canvas_deadlines` | due dates from the student's Canvas calendar feed | `ReadAuthenticated`, private |
| `remind`, `cancel_reminder` | once, daily or weekly reminders | `PrepareWrite`, private |
| `upcoming` | tasks, reminders and Canvas items merged by date | `ReadAuthenticated`, private |
| `search_chats` | FTS5 over the student's own private chats | `ReadAuthenticated`, private |
| `settings`, `disconnect` | quiet hours, nudge kinds, unlink Canvas | `PrepareWrite`, `Destructive` |
| `search_papers`, `wikipedia_lookup`, `read_page` | Semantic Scholar, MediaWiki, one public page | `ReadPublic` |
| `calculate` | arithmetic and date math, no network | `ReadPublic` |

### Canvas feed

```mermaid
flowchart LR
    S["student"] -->|"/canvas link, Settings, or paste in chat"| E["engine"]
    E -->|"check host and path"| DB[("canvas_feeds<br/>sealed")]
    T["canvas_deadlines"] --> DB
    T -->|"GET .ics"| C["Canvas"]
```

- A pasted feed link is replaced by `canvas.saved_line` before the model or trace sees it.
- Only an https `.ics` link on a `canvas.hosts` host is accepted.
- Nothing read from the feed is stored. Traces record only its length.

### Reminders

```mermaid
sequenceDiagram
    participant S as Student
    participant E as Engine
    participant B as Bot
    participant W as Web
    S->>E: remind me at 9pm
    E->>E: reminders row
    loop every tick_secs
        E->>E: due rows become notifications
    end
    B->>E: GET /notifications/outgoing
    B->>S: DM
    B->>E: POST /notifications/sent
    W->>E: GET /web/notifications
```

Limits: `reminders.max_days_ahead`, `max_chars`, `max_per_user`. Text is sealed.

## Home chat

Each student has one private home conversation (`home_id`, a UUID v5). Reminders and nudges land there as Sparky messages, so the agent reads them as history.

```mermaid
flowchart LR
  R[reminder fires] --> N[(notifications)]
  G[nudge sent] --> N
  R --> H[home]
  G --> H
  H --> W[web chat]
  W -->|reply or small talk| H
  W -->|new topic| S{home router}
  S -->|THREAD| T[thread off the question]
  S -->|HOME| H
```

- An empty home gets `home.welcome`, then onboarding starts.
- A failed or slow router call, or a message with attachments, stays in home.

## Nudges

Nudges are notifications Sparky sends on its own (`runtime/nudge/`). Every `nudges.tick_secs` it checks students active in the last `nudges.active_days`, skips quiet hours, and stops at `nudges.daily_cap` a day.

```mermaid
flowchart LR
  T[tick] --> P[active students]
  P --> Q{quiet or capped?}
  Q -->|no| R[rules: deadlines and plans]
  Q -->|no| A[background agent: events, openings, calendar, study]
  R --> S[(notifications, nudges_sent)]
  A --> S
  S --> W[web home]
  S --> D[Discord DM]
```

Rule nudges need no model call:

| Kind | When |
| --- | --- |
| `due_soon` | due within `due_soon_hours` |
| `new_item` | a new Canvas item |
| `start_early` | a `big_work` item `start_early_days` out |
| `follow_up` | an undated task said a few days ago |
| `brief` | weekday mornings when something is due |
| `week_plan` | Sunday, the week day by day |
| `after_due` | shortly after a `big_work` item was due |
| `exam_week` | several exam items in the next 7 days |
| `wins` | Friday, when items were due this week |
| `tips` | one a day in the first `tips_days` |

- `event`, `opportunity`, `calendar` and `study` run a read-only background agent. It returns `nudges.nothing` when there is nothing worth saying.
- `nudges_sent` keys stop repeats. "Not useful" feedback switches that kind off.

## Search

`search(query, source?)` is Platform's tool. The engine reads its schema from `GET /api/tools` at boot and fails if it is missing, so new Platform sources reach the model with no engine change.

```mermaid
flowchart TD
    Q["search(query, source?)"] --> S{"source?"}
    S -->|none| ST["stored pages"]
    ST -->|found| A1(["stored: passages, fetch dates"])
    ST -->|nothing| WEB["web search"]
    WEB -->|found| A2(["live: web results"])
    WEB -->|failed| A3(["none: what to try next"])
    S -->|"indexed source"| STC["stored pages of its category"]
    STC -->|found| A1
    STC -->|nothing| LIVE["the source, live"]
    S -->|"live source"| LIVE
    LIVE --> A4(["live: page text and url"])
```

- A refusal reaches the model as `InvalidArguments`.
- A failed search on 502 to 504 retries once if 5 seconds remain.
- `clubs` and Sun Devil Central events use the org's ASU sign-in on Platform and are never indexed.
- Not covered: X, Instagram, anything behind a student's own login.

## Discord surface

| Entry | Answer goes to | Visibility |
|---|---|---|
| mention in a channel | a new thread, or inline | public |
| reply to Sparky in a thread | that thread | public |
| other message in a thread | nowhere | |
| direct message | the DM | private |

- A turn is one message edited in place, at most once per `bot.edit_every_ms`.
- The final card shows steps, answer, memories used, sources as link buttons, and Helpful buttons.
- Commands: `/reset`, `/memories`, `/forget`, `/canvas link`, `/canvas unlink`. Questions are never slash commands.
- Replies with ping off need the Message Content intent.

## Failure behavior

| Failure | Response |
|---|---|
| retryable model error | retry up to `agent.max_model_retries`, then 502 |
| model slots busy | 503 |
| model call past the deadline | `Deadline` |
| bad tool arguments, Platform refusal, tool timeout | fed back as the tool result |
| repeated identical tool call | no tools next step, then `Stalled` |
| thinking used the whole completion | retry without thinking |
| prompt over budget | trim history, cut tool results |
| guardrail block | `Blocked` with `guardrail.replacement` |
| confirmation denied or expired | nothing runs |
| Platform down | no boot, readiness fails, 503 |

## Tracing

```mermaid
flowchart TD
    A["discord.message<br/>bot"] --> B["http.chat.stream<br/>engine, via traceparent"]
    B --> C["agent.run"]
    C --> E["llm<br/>prompt, reply, thinking"]
    C --> F["tool<br/>redacted args and result"]
```

- JSONL at `.sparky/traces/<request_id>.jsonl`.
- Phoenix over OTLP at `telemetry.phoenix_url`, with `user.id` and `session.id`. Empty URL turns export off.
- Secrets and cookies are redacted. `ReadAuthenticated` results appear as `[authenticated result, <n> chars]`.
- Helpful and Not helpful presses record `discord_feedback` with the `request_id`.

See [DEBUGGING.md](DEBUGGING.md) to follow one turn.

## Metrics

```mermaid
flowchart LR
    subgraph inference ["llama-server"]
        CH["chat :8000/metrics"]
        EM["embed :8001/metrics"]
    end
    GX["gpu-exporter :9835"]
    CH --> P[("prometheus :9090")]
    EM --> P
    GX --> P
    P --> G["grafana :3000"]
    EN["engine"] -->|"inference"| CH
    EN -->|"OTLP spans"| PX["phoenix :6006"]
```

Opt-in with `just metrics`, loopback only. Panels are in [deploy/README.md](../deploy/README.md).

## Configuration

```mermaid
flowchart LR
    T["sparky.toml<br/>every tunable, committed"] --> M["config"]
    E["SPARKY_SECTION__KEY env<br/>secrets, URLs; wins"] --> M
```

- `SPARKY_CONFIG_FILE` points at another file, such as an eval profile.
- Each default lives in one settings struct.
- `Config::validate` refuses at boot any combination the engine cannot serve. Nothing is clamped at runtime.
- `prompt.system_file` beats `prompt.system`, which beats the built-in prompt.

## Deployment

| Image | Holds |
|---|---|
| `sparkyai-rust` | engine and discord, picked by entrypoint |
| `sparkyai-sandbox`, `sparkyai-sandbox-proxy` | `run_sandbox` containers |
| `sparkyai-runpod` | everything plus both models for one pod |

CD rebuilds only changed images. Details in [deploy/README.md](../deploy/README.md).

## How the code is written

The same rules hold in every app, in Rust, TypeScript and Python, so a file you have not read yet looks like the ones you have.

**A file reads from top to bottom.** A line that says what it is for, then imports (standard library, other packages, our own modules), constants, types, public functions or the component, and the helpers they call. `mod.rs` and index files say what the folder holds and re-export it. A script starts with `main`, which shows the steps in order.

**A function does one thing and its name is a verb.**

| Verb | Meaning |
|---|---|
| `get`, `find`, `list` | one that must exist, one that may not, many |
| `load`, `read`, `fetch` | from disk or the store, a file or a reading, over the network |
| `save`, `remove`, `cancel`, `mark` | a change a person asked for |
| `build_`, `parse_`, `render_`, `draw_` | make a value, text to a value, a value to text, a value to the screen |
| `to_`, `x_to_y` | convert between two shapes |
| `validate_`, `ensure_`, `require_` | check a value, check the state, return the thing or the error |
| `on_`, `onX` | react to an event |
| `is_`, `has_`, `may_`, `can_` | a question with a yes or no answer |

**One thing has one name.** An error is `error`, never `e` or `err`. Names are written out: `config`, `request`, `response`, `message`, `index`. Only `ctx` stays short, for the `RequestContext` that goes everywhere. Numbers carry their unit: `_bytes`, `_ms`, `_secs`, `_chars`. A resource has the same name in the route, the tool, the store and the web client.

**A long function is a list of steps.** When a function grows past one screen, each step becomes a function with a name, and the first function shows only the order. Values that always travel together become a struct, a dataclass or an object. A number with a meaning becomes a constant.

**The easy form wins.** A `for` loop, a `match` or an early return is better than a chain that needs to be decoded.

**What shares behaviour shares a type.** A trait (Rust) or a base class (Python, `JsonHandler` in the bench stubs) holds what every kind does, and each kind writes only its own part. No base for a single kind.

**Web:** one component per file. Calls to the engine live in the `client.ts` of their area, state in a `useX.ts` hook, and a page only puts the two on the screen.

## Not built

Per-user authenticated tasks (Phase 8). Any design must let the user do login and MFA themselves, never store a password, never index authenticated content, and confirm every submission.

## Open decisions

- Chat model size and quantization.
- Whether a reranker earns its place.
- Parallel slots per `llama-server` under load.
- Default `chars_per_token`.
- Retention for conversations and traces (`store.conversation_idle_days` is 0 for now; #82 proposes 30).
- App server host.
