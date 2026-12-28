// the engine routes about chats: the turn that runs, home, and the stored threads.

import { EngineError, requestJson, requestStream } from "../engine/request";
import { type Frame, readFrames } from "../engine/sse";
import type { Answer, ChatMessage, ChatSummary, Progress, ThreadStart, Upload } from "./types";

/** One question for the engine. thread is the message a new thread starts from. */
export type Question = { message: string; conversationId: string | null; files: Upload[]; thread: ThreadStart | null };

// one turn. we post the question, and the answer comes back on the same connection as a stream:
// progress, progress, progress... answer.
//
// but why not EventSource, thats what browsers have for sse? because EventSource can only do GET,
// and we need to send a body (the message and files). so we use fetch and read the stream
// ourselves.
/** Runs one turn, calling onProgress for each progress event, and returns the answer. */
export const ask = async (question: Question, onProgress: (progress: Progress) => void, signal?: AbortSignal): Promise<Answer> => {
  const stream = await requestStream("/chat/stream", turnBody(question), signal);
  for await (const frame of readFrames(stream)) {
    if (frame.name === "progress") onProgress(JSON.parse(frame.data) as Progress);
    if (frame.name === "answer") return JSON.parse(frame.data) as Answer;
    if (frame.name === "error") throw turnError(frame);
  }
  // stream closed and we never got an answer, so the engine or something in between died in the
  // middle. without this line the chat would just sit there "thinking" forever.
  throw new EngineError(502, "the stream ended without an answer");
};

const turnBody = ({ message, conversationId, files, thread }: Question) => ({
  user_id: "",
  message,
  conversation_id: conversationId,
  continue_channel: false,
  files,
  ...(thread && !conversationId ? { parent: thread.parent, reply_to: thread.quote } : {}),
});

const turnError = (frame: Frame) => {
  const { error, status } = JSON.parse(frame.data) as { error?: string; status?: number };
  return new EngineError(status ?? 502, error ?? "the turn failed");
};

/** Approves or cancels an action the engine holds. */
export const answerConfirmation = (token: string, approve: boolean, conversationId: string) =>
  requestJson<Answer>("POST", "/confirm", { token, approve, user_id: "", conversation_id: conversationId });

/** The id of the student's home chat, where Sparky's own messages land. */
export const fetchHomeId = async (): Promise<string> => {
  const { id } = await requestJson<{ id: string }>("GET", "/web/home");
  return id;
};

/** The student's threads and older chats, newest first. Home is not among them. */
export const fetchChats = () => requestJson<ChatSummary[]>("GET", "/web/conversations");

/** The questions and answers of one chat. */
export const fetchMessages = (id: string) => requestJson<ChatMessage[]>("GET", `/web/conversations/${encodeURIComponent(id)}`);

/** Deletes one chat and its messages. */
export const deleteChat = (id: string) => requestJson<{ deleted: boolean }>("DELETE", `/web/conversations/${encodeURIComponent(id)}`);
