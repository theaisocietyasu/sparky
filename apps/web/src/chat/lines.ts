import type { Progress } from "./types";

/** One progress line on screen. */
export type Line = { key: string; text: string };

/** What a running turn shows: its steps, the draft being written, and a withdrawn draft kept on screen. */
export type LiveState = { lines: Line[]; draft: string; held: string; next: number };

/** A turn that has shown nothing yet. */
export const IDLE: LiveState = { lines: [], draft: "", held: "", next: 0 };

// state in, one event in, new state out. no react and no fetch in here, so its easy to test.
/** The state after one more progress event. */
export const applyProgress = (state: LiveState, progress: Progress): LiveState => {
  if (progress.draft) return applyDraft(state, progress);
  if (progress.slot !== undefined) return applySlot(state, progress.slot, progress);
  const line = { key: `line:${state.next}`, text: progress.text };
  return { ...state, lines: [...state.lines, line], next: state.next + 1 };
};

// the engine can take a draft back, like when the model writes something and then calls a tool
// anyway. we dont want text to vanish while someone reads it, so the old draft stays as held until
// the next one is there.
const applyDraft = (state: LiveState, { text, clear }: Progress): LiveState => {
  if (clear || !text) return { ...state, draft: "", held: state.draft || state.held };
  return { ...state, draft: text, held: "" };
};

// slot = a line that gets updated in place. "running search" turns into "search done" on the same
// line, instead of two lines.
const applySlot = (state: LiveState, slot: string, { text, clear }: Progress): LiveState => {
  const key = `slot:${slot}`;
  if (clear) return { ...state, lines: state.lines.filter((line) => line.key !== key) };
  const known = state.lines.some((line) => line.key === key);
  if (!known) return { ...state, lines: [...state.lines, { key, text }] };
  return { ...state, lines: state.lines.map((line) => (line.key === key ? { key, text } : line)) };
};
