import { type RefObject, useCallback, useRef, useState } from "react";
import { answerConfirmation, ask } from "./client";
import { describeTurnError, type Exchange, sharedLength } from "./exchanges";
import { toUpload } from "./files";
import { applyProgress, IDLE } from "./lines";
import type { Answer, ThreadStart } from "./types";
import type { useExchanges } from "./useExchanges";

type Setup = {
  chat: ReturnType<typeof useExchanges>;
  /** Stops the turn in flight, or null when none runs. */
  turnRef: RefObject<AbortController | null>;
  /** The message a new thread starts from. */
  thread: ThreadStart | null;
  /** Called when the question is on screen. */
  onSent: () => void;
  /** Called when the answer came back in another chat than the one on screen. */
  onMoved: (conversationId: string, from: string | null) => void;
};

/** The turn that runs in the chat on screen: a question, or the answer to an action Sparky holds. */
export const useTurn = ({ chat, turnRef, thread, onSent, onMoved }: Setup) => {
  const [live, setLive] = useState(IDLE);
  const [isBusy, setIsBusy] = useState(false);
  const [liveId, setLiveId] = useState(0);
  // what of the draft is already typed out on screen.
  const typedDraft = useRef("");

  const onDraftShown = useCallback((text: string) => {
    typedDraft.current = text;
  }, []);

  // the end of every turn that worked: follow the answer into its chat and put it on the exchange
  // with this id.
  const settle = (id: number, answer: Answer, revealFrom: number) => {
    const from = chat.currentId();
    if (answer.conversation_id !== from) {
      chat.follow(answer.conversation_id);
      onMoved(answer.conversation_id, from);
    }
    chat.update(id, { answer, error: null, revealFrom });
  };

  // show the question right away, before the engine answers anything. it feels instant even
  // though nothing happened yet.
  const send = async (message: string, files: File[] = []) => {
    const id = chat.add(
      message,
      files.map((file) => file.name),
    );
    onSent();
    typedDraft.current = "";
    setLiveId(id);
    setIsBusy(true);
    setLive(IDLE);
    const controller = new AbortController();
    turnRef.current = controller;
    try {
      const uploads = await Promise.all(files.map(toUpload));
      const question = { message, conversationId: chat.currentId(), files: uploads, thread };
      const answer = await ask(question, (progress) => setLive((state) => applyProgress(state, progress)), controller.signal);
      settle(id, answer, sharedLength(typedDraft.current, answer.text));
    } catch (error) {
      chat.update(id, { error: describeTurnError(error) });
    } finally {
      turnRef.current = null;
      setIsBusy(false);
      setLive(IDLE);
    }
  };

  // the student pressed approve or cancel. take the buttons away first, so nobody can approve the
  // same thing twice.
  const confirm = async (exchange: Exchange, approve: boolean) => {
    const { answer } = exchange;
    if (!answer?.confirmation) return;
    chat.update(exchange.id, { answer: { ...answer, confirmation: null } });
    const id = chat.add(approve ? "Approve" : "Cancel");
    setLiveId(id);
    setIsBusy(true);
    try {
      settle(id, await answerConfirmation(answer.confirmation.token, approve, answer.conversation_id), 0);
    } catch (error) {
      chat.update(id, { error: describeTurnError(error) });
    } finally {
      setIsBusy(false);
    }
  };

  const stop = () => turnRef.current?.abort();

  return { live, liveId, isBusy, send, confirm, stop, onDraftShown };
};
