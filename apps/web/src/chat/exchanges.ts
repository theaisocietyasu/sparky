// the page shows a chat as exchanges: a question and what sparky said to it. the engine stores a
// flat list and answers with statuses. this file turns one into the other, with no react in it.

import { describeError } from "../engine/request";
import type { Answer, ChatMessage } from "./types";

/** One exchange on screen. A message Sparky sent on its own has no question. */
export type Exchange = {
  id: number;
  question: string;
  files?: string[];
  answer: Answer | null;
  error: string | null;
  /** Where the answer starts typing out, set only for one that arrived live. */
  revealFrom?: number;
  /** Where the stored question sits in the chat, the place a thread names. */
  questionPosition?: number;
  /** Where the stored answer sits in the chat, the place a thread names. */
  answerPosition?: number;
};

const TURN_WORDING = {
  401: "Your session ended. Sign in again.",
  429: "Too many messages. Wait a minute.",
  503: "Sparky is busy. Try again shortly.",
};

/** Why a turn has no answer, in words for the student. */
export const describeTurnError = (error: unknown) => {
  if (error instanceof DOMException && error.name === "AbortError") return "Stopped.";
  return describeError(error, TURN_WORDING);
};

// the store is a flat list: user, sparky, user, sparky, sparky. the page wants pairs. so walk
// over it and put each answer on the question before it. a message sparky sent on its own (a
// reminder, a check-in) has no question, so it stands alone.
/** Pairs stored messages into exchanges, numbered after lastId. An answer with no question before it stands alone. */
export const toExchanges = (conversationId: string, messages: ChatMessage[], lastId = 0): Exchange[] => {
  const exchanges: Exchange[] = [];
  const nextId = () => lastId + exchanges.length + 1;
  for (const message of messages) {
    if (message.role === "user") {
      exchanges.push({ id: nextId(), question: message.text, answer: null, error: null, questionPosition: message.position });
      continue;
    }
    const answer = toAnswer(conversationId, message);
    const previous = exchanges[exchanges.length - 1];
    if (previous && !previous.answer && !message.notice) {
      previous.answer = answer;
      previous.answerPosition = message.position;
    } else {
      exchanges.push({ id: nextId(), question: "", answer, error: null, answerPosition: message.position });
    }
  }
  return exchanges;
};

const toAnswer = (conversationId: string, message: ChatMessage): Answer => ({
  request_id: "",
  conversation_id: conversationId,
  text: message.text,
  status: "answered",
  notice: message.notice,
});

/** The newest position among stored messages, or 0. */
export const newestPosition = (messages: ChatMessage[]) => Math.max(0, ...messages.map((message) => message.position ?? 0));

// the draft was already typed out on screen, then the final answer comes. usually its the same
// text, so find where they stop being equal and keep typing from there, instead of starting from
// zero.
/** How many characters two texts share at their start. */
export const sharedLength = (draft: string, answer: string) => {
  let length = 0;
  while (length < draft.length && length < answer.length && draft[length] === answer[length]) length++;
  return length;
};
