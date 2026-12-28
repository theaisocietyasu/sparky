import { CAMPUS, MCP } from "../campus";
import { AT, TASK } from "./beats";

/** The state of a unit in the console. */
export type Status = "stopped" | "starting" | "running" | "done";

/** A row of the unit list: its id, port, hint, and status at time t. A unit nobody starts has no statusAt. */
export type Unit = { id: string; port?: string; hint: string; statusAt?: (t: number) => Status; startedAt?: number };

/** One captured log line: when, which stream, and the text. */
export type Log = { at: number; text: string; isMeta?: boolean };

const alwaysRunning = (): Status => "running";

/** A status that is stopped before start, starting until up, then running. */
const upFrom = (start: number, up: number) => (t: number): Status => {
  if (t < start) return "stopped";
  return t < up ? "starting" : "running";
};

/** The catalog of apps/cli/src/units/mod.rs, with what bootstrap and this scene start. */
export const GROUPS: [string, Unit[]][] = [
  [
    "infra",
    [
      { id: "phoenix", port: ":6006", hint: "trace UI: one conversation, its tool calls and timings", statusAt: alwaysRunning },
      { id: "prometheus", port: ":9090", hint: "scrapes llama-server metrics" },
      { id: "grafana", port: ":3000", hint: "inference dashboards over Prometheus" },
      { id: "gpu-exporter", port: ":9835", hint: "GPU utilisation and VRAM, needs an NVIDIA GPU" },
    ],
  ],
  [
    "models",
    [
      { id: "chat", port: ":8000", hint: "llama-server chat model", statusAt: alwaysRunning },
      { id: "embed", port: ":8001", hint: "llama-server embedding model", statusAt: alwaysRunning },
    ],
  ],
  [
    "apps",
    [
      { id: "engine", port: ":8080", hint: "the agent and its HTTP surface", startedAt: AT.engine, statusAt: upFrom(AT.engine, AT.engineUp) },
      { id: "discord", hint: "serenity bot, HTTP client of the engine", startedAt: AT.discord, statusAt: upFrom(AT.discord, AT.discordUp) },
      { id: "web", port: ":5173", hint: "Vite dev server", startedAt: AT.web, statusAt: upFrom(AT.web, AT.webUp) },
    ],
  ],
  ["sandboxes", [{ id: "sandbox", hint: "what the agent runs; enter stops it being offered", statusAt: alwaysRunning }]],
  [
    "tasks",
    [
      { id: "doctor", hint: "required tools, .env, hooks" },
      { id: "setup", hint: "install every unit's deps" },
      { id: "check", hint: "fmt, lint, test every unit" },
      { id: "eval run", hint: "golden cases against the engine" },
      { id: "eval compare", hint: "fail on regression" },
      { id: TASK, hint: "[one-shot]", statusAt: (t) => (t < AT.exited ? "starting" : "done") },
    ],
  ],
  [
    "deploy",
    [
      { id: "up", hint: "dev stack: build images locally, start everything" },
      { id: "down", hint: "stop the whole stack, every profile" },
      { id: "ps", hint: "what compose has, across every profile" },
    ],
  ],
];

/** Every unit in sidebar order. */
export const UNITS = GROUPS.flatMap(([, units]) => units);

/** What each unit printed in this scene. Engine lines are its tracing events at info. */
export const LOGS: Record<string, Log[]> = {
  [TASK]: [
    { at: AT.run + 0.05, text: `$ just ${TASK}`, isMeta: true },
    { at: AT.indexed, text: "naming to ghcr.io/theaisocietyasu/sparkyai-sandbox:main done" },
    { at: AT.exited, text: "exited with 0", isMeta: true },
  ],
  engine: [
    { at: AT.engine + 0.05, text: "$ just engine", isMeta: true },
    { at: 6.8, text: "INFO engine::wiring: search tools registered, fallback: web" },
    { at: 7.0, text: "INFO engine::wiring: sandbox registered, runtime: docker, image: ghcr.io/theaisocietyasu/sparkyai-sandbox:main" },
    { at: 7.25, text: `INFO engine::wiring: mcp tools registered, server: ${MCP.name}, url: ${MCP.url}, count: ${MCP.tools.length}` },
    { at: 7.45, text: "INFO engine::wiring: platform mcp tools registered, url: https://platform.example.edu/mcp, count: 14" },
    { at: 7.6, text: "INFO engine::wiring: tools registered, integration: papers, count: 1" },
    { at: 7.75, text: "INFO engine::wiring: tools registered, integration: wikipedia, count: 1" },
    { at: AT.engineUp, text: "INFO engine::wiring: listening, addr: 0.0.0.0:8080" },
  ],
  discord: [
    { at: AT.discord + 0.05, text: "$ just discord", isMeta: true },
    { at: AT.discordUp, text: `INFO discord::bot: connected, user: Sparky, guild: ${CAMPUS.guildId}` },
  ],
  web: [
    { at: AT.web + 0.05, text: "$ just web", isMeta: true },
    { at: 12.1, text: "VITE ready in 412 ms" },
    { at: AT.webUp, text: "Local:   http://localhost:5173/" },
  ],
};
