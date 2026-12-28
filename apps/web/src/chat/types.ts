import type { NoticeKind } from "../account/types";

/** A progress line the engine sends while a turn runs. */
export type Progress = { text: string; slot?: string; clear?: boolean; draft?: boolean };

/** A source the answer rests on. */
export type Citation = { key: string; title: string; url?: string | null };

/** An action the engine holds until the student approves it. */
export type Confirmation = { token: string; tool: string; summary: string };

/** The notification behind a message Sparky sent on its own. */
export type NoticeRef = { id: string; kind: NoticeKind };

/** The answer to one turn. */
export type Answer = {
  request_id: string;
  conversation_id: string;
  text: string;
  status: string;
  citations?: Citation[];
  confirmation?: Confirmation | null;
  memories?: string[];
  notice?: NoticeRef | null;
};

/** The message a thread starts from. */
export type Parent = { conversation_id: string; position: number };

/** What a new thread starts with: the message it starts from and that message's text. */
export type ThreadStart = { parent: Parent; quote: string };

/** One thread in the sidebar, with the message it started from when it has one. */
export type ChatSummary = { id: string; title: string; updated_at: string; parent?: Parent };

/** One stored message of a chat. notice is set on a message Sparky sent on its own. */
export type ChatMessage = { position?: number; role: "user" | "assistant"; text: string; notice?: NoticeRef };

/** A file sent inline with a message. */
export type Upload = { name: string; media_type: string; size: number; data: string };
