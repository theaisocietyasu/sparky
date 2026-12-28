// the engine routes for moderators. all of them answer 403 without the manage server role.

import { requestJson } from "../engine/request";

/** One tool and whether it is offered. */
export type Tool = { name: string; description: string; on: boolean; private: boolean };

/** The instructions in force and the configured ones. */
export type Instructions = { text: string; default_text: string; changed: boolean; max_chars: number };

/** One recorded admin change. */
export type Change = {
  id: number;
  kind: "tool" | "instructions";
  key: string;
  value: unknown;
  actor: string;
  created_at: string;
};

/** An action waiting on a student. */
export type Approval = { token: string; user_id: string; tool: string; created_at: string; expires_at: string };

/** The settings that bound load. */
export type Limits = Record<string, number>;

/** What the guardrail refuses or hides, and what the policy allows. */
export type Guardrails = {
  enabled: boolean;
  denied_phrases: string[];
  protected_terms: string[];
  redaction: string;
  max_answer_chars: number;
  replacement: string;
  write_roles: string[];
  allow_authenticated_reads: boolean;
  confirm_from: string;
};

/** One request in the trace list. */
export type TraceSummary = {
  request_id: string;
  conversation_id: string;
  at: string;
  user_id: string;
  input: string;
  status: string | null;
  steps: number;
  tokens: number;
  duration_ms: number;
  trace_id?: string | null;
  phoenix_url?: string | null;
  guardrail_blocks?: number;
  guardrail_redactions?: number;
};

/** One recorded event of a trace. */
export type TraceEvent = { at: string; kind: string } & Record<string, unknown>;

/** One live query source Platform publishes. */
export type Source = { key: string; description: string; params: { name: string; required: boolean }[] };

/** Every tool, offered or not. */
export const fetchTools = () => requestJson<Tool[]>("GET", "/admin/tools");

/** Offers a tool to the model, or stops offering it. */
export const switchTool = (name: string, on: boolean) => requestJson<Change>("POST", `/admin/tools/${encodeURIComponent(name)}`, { on });

/** The system instructions. */
export const fetchInstructions = () => requestJson<Instructions>("GET", "/admin/instructions");

/** Saves the system instructions; null goes back to the configured ones. */
export const saveInstructions = (text: string | null) => requestJson<Change>("PUT", "/admin/instructions", { text });

/** Every admin change, newest first. */
export const fetchHistory = () => requestJson<Change[]>("GET", "/admin/history");

/** Puts back what one change set. */
export const rollBack = (id: number) => requestJson<Change>("POST", `/admin/rollback/${id}`);

/** The settings that bound load. */
export const fetchLimits = () => requestJson<Limits>("GET", "/admin/limits");

/** The guardrail and policy settings. */
export const fetchGuardrails = () => requestJson<Guardrails>("GET", "/admin/guardrails");

/** The actions that wait on a student. */
export const fetchApprovals = () => requestJson<Approval[]>("GET", "/admin/approvals");

/** Cancels an action that waits on a student. */
export const denyApproval = (token: string) =>
  requestJson<{ denied: boolean }>("POST", `/admin/approvals/${encodeURIComponent(token)}/deny`);

/** The newest requests. */
export const fetchTraces = () => requestJson<TraceSummary[]>("GET", "/admin/traces");

/** Every event of one request, in order. */
export const fetchTrace = (id: string) => requestJson<TraceEvent[]>("GET", `/admin/traces/${encodeURIComponent(id)}`);

/** The live sources Platform publishes. */
export const fetchSources = () => requestJson<Source[]>("GET", "/admin/sources");
