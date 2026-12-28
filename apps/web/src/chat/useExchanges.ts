import { type RefObject, useCallback, useEffect, useRef, useState } from "react";
import { useWhileVisible } from "../app/useWhileVisible";
import { fetchMessages } from "./client";
import { type Exchange, newestPosition, toExchanges } from "./exchanges";

/** How often home is checked for messages Sparky sent on its own. */
const CHECK_HOME_EVERY_MS = 60_000;

type Setup = {
  /** The chat the page is on: its id, null for a new one, undefined while home loads. */
  target: string | null | undefined;
  homeId: string | null | undefined;
  /** Stops the turn in flight, or null when none runs. */
  turnRef: RefObject<AbortController | null>;
  /** Called when a stored chat is on screen. */
  onLoaded: () => void;
  /** Called when a chat could not be loaded. */
  onMissing: () => void;
  /** Called when the newest messages of home are on screen. */
  onHomeSeen: () => void;
};

/** The exchanges of the chat on screen: loads them, adds what Sparky sends on its own, and lets a turn add and change one. */
export const useExchanges = ({ target, homeId, turnRef, onLoaded, onMissing, onHomeSeen }: Setup) => {
  const [exchanges, setExchanges] = useState<Exchange[]>([]);
  // a new object for every chat that loaded, so opening home twice marks it read twice.
  const [loaded, setLoaded] = useState<{ id: string } | null>(null);
  const [settledId, setSettledId] = useState<string | null>(null);
  // Bumped to load the same chat again.
  const [epoch, setEpoch] = useState(0);
  // refs, because a turn takes seconds, and the callbacks that run at the end would still see the
  // old state from when they started. a ref always gives the value of right now.
  const onScreen = useRef<string | null>(null);
  const lastId = useRef(0);
  const newest = useRef(0);

  useEffect(() => {
    if (target === undefined) return;
    // when you ask something in a new chat, the engine makes the chat and we move to its url.
    // that changes target, but everything is already on screen. loading it again would make it
    // blink.
    if (target === onScreen.current) return;
    turnRef.current?.abort();
    onScreen.current = target;
    newest.current = 0;
    setExchanges([]);
    if (!target) return;
    let mounted = true;
    fetchMessages(target)
      .then((messages) => {
        if (!mounted) return;
        const stored = toExchanges(target, messages);
        lastId.current = stored.length;
        newest.current = newestPosition(messages);
        onLoaded();
        setExchanges(stored);
        setLoaded({ id: target });
      })
      .catch(() => mounted && onMissing())
      .finally(() => mounted && setSettledId(target));
    return () => {
      mounted = false;
    };
    // homeId is not in this list on purpose. it arrives while a thread is still loading, and
    // running again would throw that thread away.
  }, [target, epoch, turnRef, onLoaded, onMissing]);

  useEffect(() => {
    if (homeId && loaded?.id === homeId) onHomeSeen();
  }, [homeId, loaded, onHomeSeen]);

  const addFresh = useCallback(() => {
    // dont ask while an answer is streaming, or the same message could show up twice.
    if (!homeId || turnRef.current) return;
    fetchMessages(homeId)
      .then((messages) => {
        if (onScreen.current !== homeId || turnRef.current) return;
        // only messages sparky sent by itself, and only newer than the last one we saw. position
        // only goes up, so its an easy "newer than".
        const fresh = messages.filter((message) => message.notice && (message.position ?? 0) > newest.current);
        newest.current = Math.max(newest.current, newestPosition(messages));
        if (fresh.length === 0) return;
        const added = toExchanges(homeId, fresh, lastId.current);
        lastId.current += added.length;
        setExchanges((all) => [...all, ...added]);
        onHomeSeen();
      })
      .catch(() => undefined);
  }, [homeId, turnRef, onHomeSeen]);
  const isHomeOpen = Boolean(homeId) && target === homeId;
  useWhileVisible(addFresh, CHECK_HOME_EVERY_MS, isHomeOpen);

  /** The id of the chat on screen right now, also inside a callback that started earlier. */
  const currentId = () => onScreen.current;

  /** Says that what is on screen is this chat, so its page does not load it again. */
  const follow = (id: string) => {
    onScreen.current = id;
  };

  /** Puts a new question under the others and returns its id. */
  const add = (question: string, files: string[] = []) => {
    const id = ++lastId.current;
    setExchanges((all) => [...all, { id, question, files, answer: null, error: null }]);
    return id;
  };

  /** Changes one exchange. */
  const update = (id: number, change: Partial<Exchange>) =>
    setExchanges((all) => all.map((exchange) => (exchange.id === id ? { ...exchange, ...change } : exchange)));

  /** Loads the chat on screen again, under the same id. */
  const reload = useCallback(() => {
    onScreen.current = null;
    setSettledId(null);
    setEpoch((count) => count + 1);
  }, []);

  const isWaiting = target === undefined;
  const isLoading = isWaiting || (Boolean(target) && target !== settledId && exchanges.length === 0);
  return { exchanges, isWaiting, isLoading, isHomeOpen, currentId, follow, add, update, reload };
};
