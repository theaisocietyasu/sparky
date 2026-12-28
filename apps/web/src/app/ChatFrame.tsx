import { MessagesSquare } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { type ReactNode, useCallback, useEffect, useRef, useState } from "react";
import { NavLink } from "react-router-dom";
import { fetchNotices } from "../account/client";
import Sparky from "../components/sparky/Sparky";
import { cue, useCue } from "../components/sparky/cue";
import AccountMenu from "./AccountMenu";
import ChatList from "./ChatList";
import { spring, useStill } from "./motion";
import { useWhileVisible } from "./useWhileVisible";

/** How often the bar asks whether Sparky sent something. */
const CHECK_NOTICES_EVERY_MS = 60_000;

/** The id that ties the Threads button to the sheet it opens. */
const SHEET_ID = "threads-sheet";

/**
 * The frame of the student pages: a floating bar with Sparky, which links home and shows a dot for unread
 * messages, crumb (where a thread sits), tools for the page, the threads sheet and the profile menu.
 * The threads load again when chatsVersion changes, and the dot when noticesVersion does.
 */
const ChatFrame = ({
  chatsVersion,
  noticesVersion = 0,
  crumb,
  tools,
  children,
}: {
  chatsVersion?: number;
  noticesVersion?: number;
  crumb?: ReactNode;
  tools?: ReactNode;
  children: ReactNode;
}) => {
  const still = useStill();
  const [isListOpen, setIsListOpen] = useState(false);
  const closeList = useCallback(() => setIsListOpen(false), []);

  return (
    <div className="relative isolate flex h-dvh flex-col bg-canvas text-fg">
      <Aura />
      <header className="pointer-events-none absolute inset-x-0 top-0 z-30 flex justify-center px-3 pt-3">
        <motion.nav
          aria-label="Chats"
          initial={still ? false : { y: -14, opacity: 0, filter: "blur(6px)" }}
          animate={{ y: 0, opacity: 1, filter: "blur(0px)" }}
          transition={spring.soft}
          className="bar pointer-events-auto flex h-12 w-full max-w-3xl items-center gap-1 rounded-full pl-1.5 pr-1.5"
        >
          <HomeLink noticesVersion={noticesVersion} />
          <Crumb>{crumb}</Crumb>
          <div className="flex-1" />
          {tools}
          <ThreadsButton isOpen={isListOpen} onClick={() => setIsListOpen(!isListOpen)} />
          <AccountMenu compact />
        </motion.nav>
      </header>
      <ChatList id={SHEET_ID} isOpen={isListOpen} onClose={closeList} version={chatsVersion} />
      {children}
    </div>
  );
};

/** Two slow blurred washes that drift behind the glass. */
const Aura = () => (
  <div aria-hidden className="pointer-events-none fixed inset-0 -z-10 overflow-hidden">
    <div className="aura-blob -right-40 -top-56 size-[42rem] bg-[var(--app-aura-a)]" />
    <div className="aura-blob aura-blob-late -bottom-64 -left-48 size-[38rem] bg-[var(--app-aura-b)]" />
  </div>
);

/** How many of Sparky's own messages the student has not seen. Sparky hops when one arrives. */
const useUnread = (version: number) => {
  const [unread, setUnread] = useState(0);
  const previous = useRef<number | null>(null);

  const check = useCallback(() => {
    fetchNotices()
      .then((notices) => {
        // null = this is the first check. we dont know what is new yet, so dont hop just because
        // the page opened.
        if (previous.current !== null && notices.unread > previous.current) cue();
        previous.current = notices.unread;
        setUnread(notices.unread);
      })
      .catch(() => undefined);
  }, []);

  useEffect(check, [check, version]);
  useWhileVisible(check, CHECK_NOTICES_EVERY_MS);
  return unread;
};

const HomeLink = ({ noticesVersion }: { noticesVersion: number }) => {
  const unread = useUnread(noticesVersion);
  const mood = useCue();
  return (
    <NavLink
      to="/chat"
      end
      aria-label={unread > 0 ? `Home, ${unread} new` : "Home"}
      className="flex h-9 items-center gap-2 rounded-full px-2.5 text-[15px] font-semibold tracking-tight transition-colors hover:bg-sunk/70"
    >
      <Sparky mood={mood} className="h-6 w-auto" />
      Sparky
      <AnimatePresence>
        {unread > 0 && (
          <motion.span
            key="dot"
            initial={{ scale: 0 }}
            animate={{ scale: 1 }}
            exit={{ scale: 0 }}
            transition={spring.snap}
            className="size-2 rounded-full bg-kin shadow-[0_0_0_3px_rgb(242_183_5/0.2)]"
          />
        )}
      </AnimatePresence>
    </NavLink>
  );
};

const Crumb = ({ children }: { children: ReactNode }) => {
  const still = useStill();
  const aside = { opacity: 0, x: -6, filter: "blur(4px)" };
  return (
    <AnimatePresence initial={false}>
      {children && (
        <motion.div
          key="crumb"
          initial={still ? false : aside}
          animate={{ opacity: 1, x: 0, filter: "blur(0px)" }}
          exit={still ? undefined : aside}
          transition={spring.soft}
        >
          {children}
        </motion.div>
      )}
    </AnimatePresence>
  );
};

const ThreadsButton = ({ isOpen, onClick }: { isOpen: boolean; onClick: () => void }) => {
  const still = useStill();
  return (
    <motion.button
      type="button"
      aria-label="Threads"
      aria-expanded={isOpen}
      aria-controls={SHEET_ID}
      onClick={onClick}
      whileTap={still ? undefined : { scale: 0.95 }}
      transition={spring.snap}
      className={`inline-flex h-9 items-center gap-2 rounded-full px-3 text-sm transition-colors ${
        isOpen ? "bg-sunk text-fg" : "text-dim hover:bg-sunk/70 hover:text-fg"
      }`}
    >
      <MessagesSquare className="size-4" />
      <span className="hidden sm:inline">Threads</span>
    </motion.button>
  );
};

export default ChatFrame;
