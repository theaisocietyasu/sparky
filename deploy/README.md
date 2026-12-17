# Deploy

```mermaid
flowchart LR
    subgraph local ["local / compose"]
        E1["engine"] --> SB["sandboxd"]
        D1["discord"] --> E1
        M1["chat + embed<br/>profile model"]
    end
    subgraph pod ["RunPod pod (supervisord)"]
        E2["engine<br/>wasm sandbox"]
        D2["discord"]
        M2["chat + embed"]
    end
    W["web on Vercel"] -->|"/api/engine"| E2
    E1 & E2 --> P["Platform"]
```

## Local

```bash
just bootstrap     # .env, git hooks, deps
just engine        # then in other shells: just discord, just web
just up            # compose stack, built locally
just model         # chat and embed models (profile model)
```

Set `SPARKY_PLATFORM__URL`, `SPARKY_PLATFORM__TOKEN` and `SPARKY_PLATFORM__MCP_URL` in `.env`. `engine` and `discord` share one image (`rust.Dockerfile`).

## Production (compose)

```bash
git clone https://github.com/theaisocietyasu/sparky.git && cd sparky
cp .env.example .env               # secrets; SPARKY_APP__ENV=production
SPARKY_IMAGE_TAG=main just prod-up # pulls ghcr.io images
just prod-logs engine
```

- `compose.prod.yml` exposes only engine `:8080`. Put TLS in front of it.
- Phoenix, Prometheus and Grafana are tunnel-only.

## RunPod

`ghcr.io/theaisocietyasu/sparkyai-runpod` runs all of Sparky in one pod. Pods cannot start containers, so supervisord (`deploy/runpod/supervisord.conf`) runs the processes and `run_sandbox` runs as WebAssembly.

| `SPARKY_POD_ROLE` | Runs | Needs |
|---|---|---|
| unset | models, engine, bot | GPU, CUDA 12.8+ |
| `models` | chat `:8000` and embed `:8001` only | GPU, `SPARKY_MODELS_API_KEY` |
| `apps` | engine and bot only | CPU, `SPARKY_MODEL__BASE_URL` to an OpenAI-compatible API (e.g. ASU Voyager `https://openai.rc.asu.edu/v1`) |

Pod env: `SPARKY_DISCORD__TOKEN`, `SPARKY_DISCORD__GUILD_ID`, `SPARKY_ENGINE__SERVICE_TOKEN`, `SPARKY_PLATFORM__URL`, `SPARKY_PLATFORM__TOKEN`, `SPARKY_PLATFORM__MCP_URL`, `SPARKY_MEMORY__KEY`, `SPARKY_APP__ENV=production`, `HF_TOKEN` (read token, avoids Hub rate limits). Mount a volume at `/workspace`.

- Every service listens on `127.0.0.1`. With `SPARKY_MODELS_API_KEY` the model servers listen on all interfaces and need that key.
- Phoenix runs with `SPARKY_RUN_PHOENIX=true` on `6006/http`. First sign-in is `admin@localhost` / `admin`, change it right away. Retention is `SPARKY_PHOENIX_RETENTION_DAYS` (30).
- Qwen3-4B Q4_K_M (16k context) plus Qwen3-Embedding-0.6B Q8_0 take about 5.8 GB VRAM. Trust `nvidia-smi`, not the console reading.

### Live pod

One CPU pod in `apps` role, ASU Voyager as the model, Phoenix on `6006/http`, data on a network volume at `/workspace`. It bills until stopped.

### Operating the pod

| Task | How |
|---|---|
| Deploy | Merge to `main`. CD publishes `sparkyai-runpod:<sha>`. Set the pod image to it (restarts the pod). |
| Change a secret | Edit the pod env in the console. |
| Logs | Pod logs in the console. |
| Restart | Restart the pod. |
| One-off command | Start command `bash -c "<command>; exec /usr/local/bin/sparky-start"`, restart, read logs, clear it. No SSH. |

### The engine store

| | compose | RunPod pod |
|---|---|---|
| File | `/data/sparky.db` on `enginedata` | `$SPARKY_DATA_DIR/sparky/sparky.db` |
| Backups | `/data/backups` | `$SPARKY_DATA_DIR/sparky/backups` (newest 7) |

- Keep `SPARKY_MEMORY__KEY` with the other secrets. Sealed memories do not open without it.
- Restore: stop the engine, copy a backup over the file, delete `sparky.db-wal` and `sparky.db-shm`, start.
- New host: create a pod, copy the newest backup in, start. Models download again.

### Troubleshooting

Search pod logs for `exited:`, `gave up` and `FATAL`. supervisord names the program.

| Symptom | Cause | Fix |
|---|---|---|
| Bot offline, `discord` exits | bad token or guild id | Fix pod env. Healthy start logs `connected`, then `commands registered`. |
| Bot online, never answers | `chat` or `embed` down | See below. One `could not read the chat server context` at boot is harmless. |
| exit 127, `libllama-server-impl.so` missing | `/app` not on library path | Image after PR #62, or `LD_LIBRARY_PATH=/app`. |
| `GET failed (429)` from the Hub | no `HF_TOKEN` | Set `HF_TOKEN`. |
| `out of memory` or CUDA alloc error | models too big | Lower `SPARKY_CHAT_CTX`, smaller GGUF, or bigger GPU. |
| Very slow, no `llama-server` in `nvidia-smi` | running on CPU | Recreate with CUDA 12.8+. |
| `engine` exits 1 at boot | bad config or Platform down | The line before names the field or call. |
| Pod gone | community host left | Create a new pod. |
| Image pull `unauthorized` | private package or bad tag | Make `sparkyai-runpod` public, check the CD tag. |
| CD `image (runpod)` fails | an upstream input moved | Pin or replace it in `runpod.Dockerfile`. |

Harmless on every boot: llama.cpp `control-looking token` warning, `phoenix url is unset`.

## Models

`llama-server` chat `:8000` and embed `:8001`. Details in [inference/README.md](inference/README.md).

- `just model` needs an NVIDIA GPU and the container toolkit.
- `just model-cpu` runs the same GGUFs on CPU. Set `SPARKY_CHAT_NGL=0` and `SPARKY_EMBED_NGL=0`.
- Or set `SPARKY_MODEL__BASE_URL` to any OpenAI-compatible API.

## Web

`apps/web` is a static build, deployed on Vercel (root `apps/web`). `api/engine.ts` forwards `/api/engine/*` to the engine so the session cookie is first-party.

1. Discord app, OAuth2: add redirect `https://<site>/api/engine/web/callback`. Copy client id and secret.
2. Engine env: `SPARKY_WEB__ENABLED=true`, `SPARKY_WEB__DISCORD_CLIENT_ID`, `SPARKY_WEB__DISCORD_CLIENT_SECRET`, `SPARKY_WEB__SESSION_KEY` (`openssl rand -base64 32`), `SPARKY_WEB__PUBLIC_URL=https://<site>/api/engine`, `SPARKY_WEB__SITE_URL=https://<site>`, `SPARKY_HTTP__CORS_ORIGINS='["https://<site>"]'`. Restart.
3. Vercel env: `VITE_ENGINE_URL=/api/engine`, `ENGINE_URL=<engine https origin>`. Redeploy (`VITE_*` is build time).
4. Open `https://<site>/chat`, sign in, send a message. Moderators also see Admin.

## The sandbox

| Runtime | Where | How |
|---|---|---|
| docker (default) | compose `sandboxd` (`docker:27-dind`) or local docker | `ghcr.io/theaisocietyasu/sparkyai-sandbox`, read-only root, non-root, `noexec` workspace |
| wasm | RunPod | bash, python3 (stdlib), grep, sed, rg, coreutils; no network |

- Egress on: public HTTP and HTTPS only, through `sparkyai-sandbox-proxy` (`deploy/sandbox/squid.conf`).
- `just sandbox-images` builds both images. `just sandbox-down` removes the containers.
- `sandbox.required = true` refuses to boot without a runtime.
- Wasm packages: `deploy/wasm/fetch.sh deploy/wasm/packages.txt <folder>`, then point `sandbox.wasm_packages` at it. First run compiles for about a minute.

## Images

On push to `main`, CD builds only changed images, tagged `<sha>` and `main`: `sparkyai-rust`, `sparkyai-sandbox`, `sparkyai-sandbox-proxy`, `sparkyai-runpod`. `workflow_dispatch` rebuilds all.

## Observability

```mermaid
flowchart LR
    A["engine, discord"] -->|"OTLP"| PX["Phoenix :6006<br/>llm spans, events"]
    L["llama-server --metrics"] --> PR["Prometheus :9090"]
    PR --> G["Grafana :3000"]
    PX --> LO["loupe (fine-tuning)"]
```

- `just phoenix` starts Phoenix on loopback. Set `SPARKY_TELEMETRY__PHOENIX_URL=http://localhost:6006` (compose apps: `SPARKY_PHOENIX_URL=http://phoenix:6006`). Empty disables export.
- Phoenix holds full prompts and has no auth by default. No host port in production. Set `SPARKY_TELEMETRY__PHOENIX_API_KEY` when it authenticates.
- `just metrics` starts Prometheus and Grafana on loopback. `just gpu-metrics` adds GPU panels.
- Grafana password: `SPARKY_GRAFANA_PASSWORD` (default `admin`). Change it before exposing.

### Reading the dashboard

| Panel | Metric | Reads as |
|---|---|---|
| Generation throughput | `rate(llamacpp:tokens_predicted_total[1m])` | tokens per second, all requests |
| Prompt throughput | `llamacpp:prompt_tokens_total`, `..._cached_total` | evaluated vs. cached |
| Queue | `llamacpp:requests_processing`, `..._deferred` | deferred > 0 means waiting for a slot |
| Batching efficiency | `llamacpp:n_busy_slots_per_decode` | near 1 with a queue means raise `--parallel` |
| Prompt cache hit rate | cached / (cached + new) | stays high with a stable system prompt |
| Server-reported speed | `llamacpp:predicted_tokens_seconds` | llama-server's running average |
| Context ceiling | `llamacpp:n_tokens_max` | largest context one slot takes |

Both servers start with two slots (`SPARKY_CHAT_PARALLEL`, `SPARKY_EMBED_PARALLEL`). Each slot gets `--ctx-size / N`, so raise both together.
