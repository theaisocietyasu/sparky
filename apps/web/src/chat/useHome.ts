import { useEffect, useState } from "react";
import { fetchChats, fetchHomeId } from "./client";
import type { ChatSummary } from "./types";

/**
 * The id of the student's home chat (undefined while it loads, null when there is none) and the
 * threads that start from its messages. The threads load again when version changes.
 */
export const useHome = (version: number) => {
  const [homeId, setHomeId] = useState<string | null | undefined>(undefined);
  const [threads, setThreads] = useState<ChatSummary[]>([]);

  useEffect(() => {
    let mounted = true;
    fetchHomeId()
      .then((id) => mounted && setHomeId(id))
      .catch(() => mounted && setHomeId(null));
    return () => {
      mounted = false;
    };
  }, []);

  useEffect(() => {
    if (!homeId) return;
    let mounted = true;
    fetchChats()
      .then((chats) => mounted && setThreads(chats.filter((chat) => chat.parent?.conversation_id === homeId)))
      .catch(() => undefined);
    return () => {
      mounted = false;
    };
  }, [homeId, version]);

  return { homeId, threads };
};
