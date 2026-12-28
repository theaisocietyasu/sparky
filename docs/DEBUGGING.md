# Debugging

Where to look when a turn goes wrong. How the system is built is in [ARCHITECTURE.md](ARCHITECTURE.md).

## Follow one turn

Every turn has a `request_id`. Find it first, then read the turn in this order.

```mermaid
flowchart LR
    Q["request_id"] --> J[".sparky/traces/request_id.jsonl<br/>every TraceEvent, in order"]
    Q --> A["/admin/traces/request_id<br/>same records, web"]
    Q --> P["Phoenix<br/>span tree per conversation"]
    J --> L["logs<br/>.sparky/logs/unit.log or pod logs"]
```

- The JSONL trace is the full record: the prompt size, each model call, each policy decision, each tool call with its result, and how the run ended (`Completed` with a `RunStatus`).
- `/admin/traces` lists turns by user and the start of the question, each with its `request_id` and a Phoenix link. A `/chat` response carries `request_id` too.
- Raise detail with `log_level` in `sparky.toml` or `SPARKY_APP__LOG_LEVEL`, for example `info,engine=debug`.

## Where each part of a turn lives

```mermaid
flowchart TD
    D["discord.message span<br/>apps/discord/src/bot/message/address.rs"] --> R["http.chat.stream span<br/>apps/engine/src/routes/chat.rs"]
    R --> RUN["agent.run span<br/>runtime/harness/agent/mod.rs"]
    RUN --> STEP["one step<br/>agent/step.rs"]
    STEP --> PR["prompt assembly<br/>agent/prompt/assemble.rs"]
    STEP --> LLM["llm span<br/>agent/call/mod.rs"]
    STEP --> POL["policy, held actions<br/>agent/execute.rs authorize_all"]
    STEP --> TOOL["tool span<br/>agent/execute.rs run_tool"]
    TOOL --> T["the tool itself<br/>runtime/tools/"]
    RUN --> STORE["conversations, memories, confirmations<br/>stores/sqlite/"]
```

Engine paths are under `apps/engine/src/`.

## Symptoms

| What you see | Look at | Usually |
|---|---|---|
| Bot never answers | pod logs for `discord` and `engine`; `/health/ready` | bad token or guild id, engine down, or every turn slot busy (`every turn slot is busy`) |
| Answer is "I kept repeating the same steps" | trace: `ToolCall` events, then `Completed` with `Stalled` | the model called the same tool with the same arguments twice in a row |
| Answer stops early or says it ran out of time | `Completed` status `StepLimit` or `Deadline` | `agent.max_steps` or the request budget; a slow tool eats the deadline |
| Answer ignores something it should know | the prompt on the `llm` span, `ContextAssembled`, `MemoryRecalled` | history or tool results were cut to fit `agent.prompt_budget_tokens` |
| A tool result is "error: ..." | the `ToolCall` event and the `tool` span | the text after `error:` is the tool's own reason |
| A tool name shows as `[hidden]` | `GuardrailRedacted` | the guardrail replaced a protected term |
| "please confirm" never resolves | `PolicyDecision`, then `/admin/approvals` | the approval expired or was answered by someone else |
| A new Platform tool is missing | engine boot logs, `/admin/tools` | the engine lists Platform MCP tools only at boot; restart it |
| No nudges arrive | `nudges for one student failed` with `tenant`, `user` and the step | quiet hours, the daily cap, or a store error named in the message |
| Memory or Canvas link is gone | `a sealed ... does not open` | `SPARKY_MEMORY__KEY` changed; the old rows need the old key |

Pod-level failures (images, CUDA, Hugging Face) are in [deploy/README.md](../deploy/README.md#troubleshooting).

## Reproduce

- `just engine` with the same `sparky.toml`, then send the question to `/chat` with the service token.
- `just eval run` replays the golden cases; add the failing question as a case in `apps/evals/cases/` so it stays fixed.
- Tests: `cargo test -p engine <name>`. Every trait has a double in `core/tests/support`, so a failing turn can be rebuilt without a model or Platform.
