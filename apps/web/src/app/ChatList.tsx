import { Trash2 } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { NavLink, useNavigate, useParams } from "react-router-dom";
import { deleteChat, fetchChats } from "../chat/client";
import type { ChatSummary } from "../chat/types";
import { arrive, EASE, settled, spring, useStill } from "./motion";
import { useDismiss } from "./useDismiss";

/** Rows past this one arrive together, so a long list does not trickle in. */
const LAST_DELAYED_ROW = 8;

/** The student's threads in a sheet under the bar: open one, or delete it. Reloads when version changes. */
const ChatList = ({ id, isOpen, onClose, version = 0 }: { id: string; isOpen: boolean; onClose: () => void; version?: number }) => {
  const [chats, setChats] = useState<ChatSummary[] | null>(null);
  const { id: openId } = useParams();
  const navigate = useNavigate();
  const still = useStill();
  const sheet = useRef<HTMLDivElement>(null);
  useDismiss(sheet, isOpen, onClose, `[aria-controls='${id}']`);

  useEffect(() => {
    let mounted = true;
    fetchChats()
      .then((all) => mounted && setChats(all))
      .catch(() => mounted && setChats([]));
    return () => {
      mounted = false;
    };
  }, [version]);

  const remove = async (chat: ChatSummary) => {
    try {
      await deleteChat(chat.id);
    } catch {
      return;
    }
    setChats((all) => all?.filter((other) => other.id !== chat.id) ?? null);
    if (chat.id === openId) navigate("/chat");
  };

  return (
    <AnimatePresence>
      {isOpen && (
        <motion.div
          ref={sheet}
          id={id}
          initial={still ? false : { opacity: 0, y: -8, scale: 0.97, filter: "blur(8px)" }}
          animate={{ opacity: 1, y: 0, scale: 1, filter: "blur(0px)" }}
          exit={still ? undefined : { opacity: 0, y: -6, scale: 0.98, filter: "blur(6px)", transition: { duration: 0.15, ease: EASE } }}
          transition={spring.soft}
          className="glass fixed inset-x-3 top-[4.25rem] z-40 mx-auto max-h-[min(28rem,70dvh)] max-w-3xl origin-top overflow-y-auto rounded-3xl p-2 sm:left-auto sm:right-[max(0.75rem,calc((100vw-48rem)/2))] sm:w-80"
        >
          {chats && chats.length > 0 ? (
            <ul aria-label="Threads" className="space-y-0.5">
              <AnimatePresence initial={!still}>
                {chats.map((chat, index) => (
                  <Row key={chat.id} chat={chat} index={index} onOpen={onClose} onDelete={() => remove(chat)} />
                ))}
              </AnimatePresence>
            </ul>
          ) : (
            <p className="px-3 py-6 text-center text-sm text-dim">{chats ? "No threads yet. A new topic in home starts one." : "Loading"}</p>
          )}
        </motion.div>
      )}
    </AnimatePresence>
  );
};

const Row = ({ chat, index, onOpen, onDelete }: { chat: ChatSummary; index: number; onOpen: () => void; onDelete: () => void }) => {
  const still = useStill();
  return (
    <motion.li
      layout={!still}
      initial={arrive(still, { y: 6 })}
      animate={settled}
      exit={still ? undefined : { opacity: 0, height: 0, transition: { duration: 0.18, ease: EASE } }}
      transition={{ ...spring.soft, delay: Math.min(index, LAST_DELAYED_ROW) * 0.025 }}
      className="group relative"
    >
      <NavLink
        to={`/chat/${chat.id}`}
        onClick={onOpen}
        className={({ isActive }) =>
          `flex h-10 items-center rounded-2xl pl-3 pr-10 text-sm transition-colors ${
            isActive ? "bg-sunk font-medium text-fg" : "text-dim hover:bg-sunk/70 hover:text-fg"
          }`
        }
      >
        <span className="truncate">{chat.title}</span>
      </NavLink>
      <button
        type="button"
        onClick={onDelete}
        aria-label={`Delete thread ${chat.title}`}
        className="absolute right-1.5 top-1/2 grid size-7 -translate-y-1/2 place-items-center rounded-full text-dim opacity-60 transition md:opacity-0 hover:text-bad focus-visible:opacity-100 group-hover:opacity-100"
      >
        <Trash2 className="size-3.5" />
      </button>
    </motion.li>
  );
};

export default ChatList;
