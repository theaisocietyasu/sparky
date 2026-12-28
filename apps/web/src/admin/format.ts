import type { Change, TraceEvent, TraceSummary } from "./client";

/** How many characters of a value a one-line text shows. */
const MAX_INSTRUCTION_CHARS = 80;
const MAX_FIELD_CHARS = 60;

/** How many fields of an event its one-line text names. */
const MAX_FIELDS = 3;

/** Badge tones. */
export type Tone = "good" | "warn" | "bad" | "plain";

const STATUSES: Record<string, [Tone, string]> = {
  answered: ["good", "Answered"],
  awaiting_confirmation: ["plain", "Waiting"],
  cancelled: ["plain", "Cancelled"],
  step_limit: ["warn", "Step limit"],
  stalled: ["warn", "Stalled"],
  deadline: ["warn", "Deadline"],
  blocked: ["bad", "Blocked"],
  error: ["bad", "Error"],
};

/** A time as the browser's local date and time, or the text as given when it is not a time. */
export const formatTime = (iso: string) => {
  const time = new Date(iso);
  if (Number.isNaN(time.getTime())) return iso;
  return time.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" });
};

/** A duration in milliseconds, short. */
export const formatDuration = (ms: number) => (ms >= 1000 ? `${(ms / 1000).toFixed(1)} s` : `${ms} ms`);

/** One admin change in words. */
export const describeChange = ({ kind, key, value }: Change) => {
  if (kind === "tool") return `${key} ${value === true ? "on" : "off"}`;
  if (value === null) return "Instructions reset to the configured ones";
  return `Instructions: ${String(value).slice(0, MAX_INSTRUCTION_CHARS)}`;
};

/** The tone and label of how a request ended; null is a request still running. */
export const describeStatus = (status: string | null): [Tone, string] => {
  if (!status) return ["plain", "Running"];
  return STATUSES[status] ?? ["plain", status];
};

/** An event kind in words: tool_call becomes Tool call. */
export const describeKind = (kind: string) => {
  const words = spaced(kind);
  return words.charAt(0).toUpperCase() + words.slice(1);
};

/** The first short fields of a trace event, as one line. */
export const describeEvent = ({ at: _at, kind: _kind, ...fields }: TraceEvent) =>
  Object.entries(fields)
    .filter(([, value]) => ["string", "number", "boolean"].includes(typeof value))
    .slice(0, MAX_FIELDS)
    .map(([name, value]) => `${spaced(name)}: ${String(value).slice(0, MAX_FIELD_CHARS)}`)
    .join(", ");

/** What the guardrail did on a request, or null when it did nothing. */
export const describeGuardrail = ({ guardrail_blocks: blocks, guardrail_redactions: redactions }: TraceSummary) => {
  const parts: string[] = [];
  if (blocks) parts.push(`${blocks} blocked`);
  if (redactions) parts.push(`${redactions} redacted`);
  return parts.length > 0 ? `${parts.join(", ")} by the guardrail` : null;
};

/** The overview figures for the newest traces. */
export const summarizeTraces = (traces: TraceSummary[]) => {
  const finished = traces.filter((trace) => trace.status !== null);
  const answered = finished.filter((trace) => trace.status === "answered");
  return {
    requests: traces.length,
    medianMs: median(finished.map((trace) => trace.duration_ms)),
    tokens: traces.reduce((total, trace) => total + trace.tokens, 0),
    answeredPercent: finished.length > 0 ? Math.round((answered.length / finished.length) * 100) : null,
    users: new Set(traces.map((trace) => trace.user_id)).size,
  };
};

/** The middle value, the lower one of two, or null for no values. */
const median = (values: number[]) => {
  if (values.length === 0) return null;
  const sorted = [...values].sort((a, b) => a - b);
  return sorted[Math.floor((sorted.length - 1) / 2)];
};

const spaced = (name: string) => name.replace(/_/g, " ");
