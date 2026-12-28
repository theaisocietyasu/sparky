import { describe, expect, it } from "vitest";
import { applyProgress } from "./lines";

const empty = { lines: [], draft: "", held: "", next: 0 };

describe("applyProgress", () => {
  it("replaces a line by slot, removes it on clear, and appends lines with no slot", () => {
    let state = applyProgress(empty, { text: "searching", slot: "t1" });
    state = applyProgress(state, { text: "thinking" });
    state = applyProgress(state, { text: "searched: 3 results", slot: "t1" });
    expect(state.lines.map((line) => line.text)).toEqual(["searched: 3 results", "thinking"]);
    state = applyProgress(state, { text: "", slot: "t1", clear: true });
    expect(state.lines.map((line) => line.text)).toEqual(["thinking"]);
  });

  it("keeps a draft answer apart from the steps", () => {
    const state = applyProgress(empty, { text: "The library opens", draft: true });
    expect(state.draft).toBe("The library opens");
    expect(state.lines).toEqual([]);
  });

  it("holds a withdrawn draft on screen until the next draft replaces it", () => {
    let state = applyProgress(empty, { text: "I think it is sunny", draft: true });
    state = applyProgress(state, { text: "", slot: "answer", clear: true, draft: true });
    expect(state.draft).toBe("");
    expect(state.held).toBe("I think it is sunny");
    state = applyProgress(state, { text: "Sunny and 78", draft: true });
    expect(state.draft).toBe("Sunny and 78");
    expect(state.held).toBe("");
  });
});
