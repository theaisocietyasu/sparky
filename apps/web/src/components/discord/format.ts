// the site shows how sparky looks in discord. so these have to match what the bot really prints,
// otherwise the demo shows a product that doesnt exist.

/**
 * The text of a Sparky reply, built the way the bot builds it.
 * Mirrors apps/discord/src/render/card.rs and TraceEvent::progress in the engine.
 */

/** Header while a turn runs and no answer is being written. */
const THINKING = "**Sparky is working on it…**";

/** Header once the answer is being written. */
const ANSWERING = "**Sparky is answering…**";

/** Frames the header spinner cycles through, one per edit. */
const SPINNER = ["◐", "◓", "◑", "◒"];

/** Characters of arguments and result on a progress line, progress_detail_chars in sparky.toml. */
const MAX_DETAIL_CHARS = 160;

/** Characters of a thought on a progress line, progress_thought_chars in sparky.toml. */
const MAX_THOUGHT_CHARS = 600;

/** Characters of the label on a source button. */
const MAX_LABEL_CHARS = 40;

/** Characters of the name Discord gives a thread. */
const MAX_THREAD_NAME_CHARS = 100;

/** Arguments of one tool call. */
export type Args = Record<string, string>;

/** One tool call of a turn: the tool, its arguments, and what came back. */
export type ToolCall = { tool: string; args: Args; output: string };

/** The line of a model step that has not answered yet. */
export const thinkingStep = () => "\u{1f914} thinking";

/** The line of a model step that showed its thought. */
export const thoughtStep = (text: string) => `\u{1f4ad} ${clip(oneLine(text), MAX_THOUGHT_CHARS)}`;

/** The line of a tool call that is still running. */
export const toolStarted = (tool: string, args: Args) => {
  const activity = tool === "search" ? "searching" : "running";
  return `\u{1f527} \`${tool}\`${describeArgs(args)} — ${activity}`;
};

/** The line of a tool call that returned. */
export const toolDone = (tool: string, args: Args, output: string) => {
  const call = `\`${tool}\`${describeArgs(args)}`;
  const shown = clip(oneLine(output), MAX_DETAIL_CHARS);
  return shown ? `✅ ${call} → ${shown}` : `✅ ${call} — nothing came back`;
};

/** What search returns when a source answered live: its key and the page it fetched. */
export const liveResult = (source: string, url: string, text: string) => `Live result from ${source} (${url}):\n\n${text}`;

/** What search returns for one stored page. */
export const storedResult = (title: string, url: string, age: string, text: string) =>
  `[1] ${title} - ${url} (stored copy, fetched ${age})\n${text}`;

/** The message while the turn runs: spinner header, steps, then the answer so far. */
export const runningCard = (steps: string[], frame: number, draft?: string) => {
  const title = draft ? ANSWERING : THINKING;
  const header = `${SPINNER[frame % SPINNER.length]} ${title}`;
  const card = [header, ...steps.map(subtext)].join("\n");
  return draft ? `${card}\n\n${draft}` : card;
};

/** The finished turn: steps, then the answer. */
export const finishedCard = (steps: string[], answer: string) =>
  [steps.map(subtext).join("\n"), answer.trim()].filter(Boolean).join("\n\n");

/** The label a source button carries: its title, held to what fits. */
export const sourceLabel = (title: string) => clip(title.replace(/_/g, " ").trim(), MAX_LABEL_CHARS);

/** The name of the thread a mention opens: its question. */
export const threadName = (question: string) => clip(oneLine(question), MAX_THREAD_NAME_CHARS) || "Question";

/** The arguments a call was made with, sorted by key as serde_json prints them. */
const describeArgs = (args: Args) => {
  const shown = Object.keys(args)
    .sort()
    .map((key) => `${key}: ${args[key]}`);
  return shown.length > 0 ? ` (${clip(oneLine(shown.join(", ")), MAX_DETAIL_CHARS)})` : "";
};

/** One step as a small grey line. */
const subtext = (step: string) => `-# ${step}`;

/** Text as one line, with runs of whitespace collapsed. */
const oneLine = (text: string) => text.split(/\s+/).filter(Boolean).join(" ");

// Array.from splits by character and not by utf-16 unit, so an emoji at the cut doesnt get sliced
// in half.
/** Text held to limit characters, with an ellipsis when it was cut. */
const clip = (text: string, limit: number) => {
  const chars = Array.from(text);
  if (chars.length <= limit) return text;
  return `${chars.slice(0, limit - 1).join("").trimEnd()}…`;
};
