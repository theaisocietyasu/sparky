import { describe, expect, it } from "vitest";
import { describeChange, describeEvent, describeGuardrail, describeKind, describeStatus, formatDuration, summarizeTraces } from "./format";

const TRACE = { conversation_id: "c", at: "", input: "", steps: 1, tokens: 10 };

describe("admin format", () => {
  it("counts answered share, median time, tokens and people over finished traces", () => {
    const figures = summarizeTraces([
      { ...TRACE, request_id: "a", user_id: "1", status: "answered", duration_ms: 100 },
      { ...TRACE, request_id: "b", user_id: "2", status: "error", duration_ms: 300 },
      { ...TRACE, request_id: "c", user_id: "1", status: null, duration_ms: 0 },
    ]);
    expect(figures).toEqual({ requests: 3, medianMs: 100, tokens: 30, answeredPercent: 50, users: 2 });
    expect(summarizeTraces([])).toMatchObject({ medianMs: null, answeredPercent: null });
  });

  it("names statuses, kinds, durations and changes", () => {
    expect(describeStatus("answered")).toEqual(["good", "Answered"]);
    expect(describeStatus(null)).toEqual(["plain", "Running"]);
    expect(describeStatus("new_kind")).toEqual(["plain", "new_kind"]);
    expect(describeKind("tool_call")).toBe("Tool call");
    expect(formatDuration(950)).toBe("950 ms");
    expect(formatDuration(2500)).toBe("2.5 s");
    expect(describeChange({ id: 1, kind: "tool", key: "x", value: false, actor: "a", created_at: "" })).toBe("x off");
    expect(describeEvent({ at: "t", kind: "tool_call", name: "search", args: { q: 1 }, ok: true })).toBe("name: search, ok: true");
  });

  it("says what the guardrail did, and nothing when it did nothing", () => {
    const trace = { ...TRACE, request_id: "a", user_id: "1", status: "blocked", duration_ms: 1 };
    expect(describeGuardrail({ ...trace, guardrail_blocks: 1, guardrail_redactions: 2 })).toBe("1 blocked, 2 redacted by the guardrail");
    expect(describeGuardrail({ ...trace, guardrail_blocks: 0 })).toBeNull();
  });
});
