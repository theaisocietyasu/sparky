import { finishedCard, runningCard, thinkingStep, thoughtStep, toolDone, toolStarted, type ToolCall } from "@/components/discord/format";

/** A held action: the tool, its arguments as the engine prints them, and the answer once approved. */
type Held = { tool: string; args: string; done: string };

/** One question and how Sparky answers it. */
export type Turn = {
  question: string;
  thought: string;
  calls: ToolCall[];
  wrap: string;
  answer: string;
  held?: Held;
};

/** When each beat of a turn happens, in seconds from the start of its scene. */
export type Beats = {
  /** The student types the question from typing to typedOut, and sends it. */
  typing: number;
  typedOut: number;
  sent: number;
  /** The card is posted, and finished. */
  posted: number;
  finished: number;
  /** The student presses approve, when an action is held. */
  pressed?: number;
  end: number;
};

/** Seconds between edits of the card, as bot.edit_every_ms. */
const EDIT_EVERY = 1.5;

/** Seconds a student needs per character of a question. */
const SECS_PER_CHAR = 0.028;

/** When everything in a turn happens. */
export const beatsOf = (turn: Turn): Beats => {
  const typing = 0.9;
  const typedOut = typing + Math.min(2.6, Math.max(1.4, turn.question.length * SECS_PER_CHAR));
  const sent = typedOut + 0.3;
  const posted = sent + 0.5;
  const finished = posted + 3 * EDIT_EVERY;
  if (!turn.held) return { typing, typedOut, sent, posted, finished, end: finished + 2.2 };
  const pressed = finished + 1.8;
  return { typing, typedOut, sent, posted, finished, pressed, end: pressed + 1.2 + 2.2 };
};

/** The card since seconds after it was first posted, or null before. */
export const runningAt = (turn: Turn, since: number) => {
  if (since < 0) return null;
  if (since < EDIT_EVERY) return runningCard([thinkingStep()], 0);
  const thought = thoughtStep(turn.thought);
  if (since < 2 * EDIT_EVERY) return runningCard([thought, ...turn.calls.map((call) => toolStarted(call.tool, call.args))], 1);
  if (since < 3 * EDIT_EVERY) return runningCard([thought, ...callsDone(turn), thinkingStep()], 2);
  return finishedTurn(turn);
};

/** The finished card, with the approval line when an action is held. */
export const finishedTurn = (turn: Turn) => {
  const answer = turn.held ? `${turn.answer}\n\n${approvalLine(turn.held)}` : turn.answer;
  return finishedCard(allSteps(turn), answer);
};

/** The card once the held action was approved: the old steps, the approval, and the result. */
export const approvedTurn = (turn: Turn, held: Held) => finishedCard([...allSteps(turn), "approved"], held.done);

const allSteps = (turn: Turn) => [thoughtStep(turn.thought), ...callsDone(turn), thoughtStep(turn.wrap)];

const callsDone = (turn: Turn) => turn.calls.map((call) => toolDone(call.tool, call.args, call.output));

/** The approval line the bot appends for a held action, as render::card writes it. */
const approvalLine = (held: Held) =>
  `**\`${held.tool}\` needs your approval:** Run \`${held.tool}\` with ${held.args}. This posts or submits externally.`;
