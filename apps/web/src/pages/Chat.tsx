import { ArrowLeft } from "lucide-react";
import { motion } from "motion/react";
import { useCallback, useRef, useState } from "react";
import { Link, useLocation, useNavigate, useParams } from "react-router-dom";
import { markNoticesRead } from "../account/client";
import ChatFrame from "../app/ChatFrame";
import { spring, useStill } from "../app/motion";
import { deleteChat, fetchHomeId } from "../chat/client";
import type { Exchange } from "../chat/exchanges";
import type { ThreadStart } from "../chat/types";
import { useDraft } from "../chat/useDraft";
import { useExchanges } from "../chat/useExchanges";
import { useFollow } from "../chat/useFollow";
import { useHome } from "../chat/useHome";
import { useTurn } from "../chat/useTurn";
import ClearHome from "../components/chat/ClearHome";
import Composer from "../components/chat/Composer";
import ExchangeRow from "../components/chat/ExchangeRow";
import Welcome from "../components/chat/Welcome";

/** The path that starts a thread off the home message the page was sent with. */
const NEW_THREAD = "new";

// this page only connects things. which chat we are on, its exchanges, the turn that runs and the
// message being written are each a hook in src/chat, and what you see is in src/components/chat.
/**
 * /chat is home: the one chat Sparky's own messages land in. /chat/:id is a thread or an older chat, and
 * /chat/new starts a thread off a home message.
 */
const Chat = () => {
  const { id: opened } = useParams();
  const location = useLocation();
  const navigate = useNavigate();
  const still = useStill();
  const [chatsVersion, setChatsVersion] = useState(0);
  const [noticesVersion, setNoticesVersion] = useState(0);
  const turnRef = useRef<AbortController | null>(null);

  const { homeId, threads } = useHome(chatsVersion);
  const thread = opened === NEW_THREAD ? ((location.state as ThreadStart | null) ?? null) : null;
  // undefined while the home id loads; null is a new conversation.
  const target = opened === NEW_THREAD ? null : (opened ?? homeId);

  const { scrollerProps, pin, land } = useFollow(still);
  const goHome = useCallback(() => navigate("/chat", { replace: true }), [navigate]);
  const markHomeRead = useCallback(() => {
    markNoticesRead()
      .then(() => setNoticesVersion((version) => version + 1))
      .catch(() => undefined);
  }, []);

  const chat = useExchanges({ target, homeId, turnRef, onLoaded: land, onMissing: goHome, onHomeSeen: markHomeRead });
  const turn = useTurn({
    chat,
    turnRef,
    thread,
    onSent: pin,
    onMoved: (conversationId, from) => {
      // A new topic asked in home comes back in a thread of its own; Back returns to home.
      navigate(`/chat/${conversationId}`, { replace: from !== homeId });
      setChatsVersion((version) => version + 1);
    },
  });
  const draft = useDraft();

  const send = (text: string, files: File[] = []) => {
    const message = text.trim();
    if ((!message && files.length === 0) || turn.isBusy) return;
    draft.clear();
    turn.send(message, files);
  };

  /** Deletes home and its messages; the engine makes it again with a fresh welcome. */
  const clearHome = async () => {
    if (!homeId || turn.isBusy) return;
    try {
      await deleteChat(homeId);
      await fetchHomeId();
    } catch {
      return;
    }
    chat.reload();
    setChatsVersion((version) => version + 1);
  };

  /** The thread controls under one home message. */
  const threadsOf = ({ answer, answerPosition: position }: Exchange) => {
    if (!chat.isHomeOpen || !homeId || position === undefined || !answer) return undefined;
    const started = threads.filter((summary) => summary.parent?.position === position);
    const start: ThreadStart = { parent: { conversation_id: homeId, position }, quote: answer.text };
    return {
      count: started.length,
      onOpen: started[0] ? () => navigate(`/chat/${started[0].id}`) : undefined,
      onStart: () => navigate(`/chat/${NEW_THREAD}`, { state: start }),
    };
  };

  /** The thread a home question was moved into, if any. */
  const threadOfQuestion = ({ questionPosition: position }: Exchange) => {
    if (!chat.isHomeOpen || position === undefined) return undefined;
    return threads.find((summary) => summary.parent?.position === position);
  };

  const { exchanges } = chat;
  const hasExchanges = exchanges.length > 0;
  const isEmpty = !hasExchanges && !chat.isLoading && !thread;
  const isThread = Boolean(homeId) && !chat.isHomeOpen && !chat.isWaiting;
  const composer = (
    <motion.div layoutId="composer" layout={!still} transition={spring.glide}>
      <Composer
        value={draft.text}
        onChange={draft.setText}
        onSend={() => send(draft.text, draft.files)}
        onStop={turn.stop}
        busy={turn.isBusy}
        files={draft.files}
        fileError={draft.fileError}
        onAttach={draft.attach}
        onRemoveFile={draft.removeFile}
      />
    </motion.div>
  );

  return (
    <ChatFrame
      chatsVersion={chatsVersion}
      noticesVersion={noticesVersion}
      tools={chat.isHomeOpen && hasExchanges ? <ClearHome onClear={clearHome} disabled={turn.isBusy} /> : undefined}
      crumb={isThread ? <BackToHome /> : undefined}
    >
      {chat.isWaiting && <main className="flex-1" />}
      {!chat.isWaiting && isEmpty && <Welcome composer={composer} onAsk={send} />}
      {!chat.isWaiting && !isEmpty && (
        <main className="relative flex min-h-0 flex-1 flex-col">
          <div {...scrollerProps} className="fade-under-bar flex-1 overflow-y-auto [scrollbar-gutter:stable]">
            {thread && <Quote text={thread.quote} />}
            <ol aria-label="Conversation" className={`mx-auto flex w-full max-w-3xl flex-col gap-8 px-4 pb-48 ${thread ? "pt-8" : "pt-24"}`}>
              {exchanges.map((exchange, index) => (
                <ExchangeRow
                  key={exchange.id}
                  exchange={exchange}
                  turn={turn}
                  isOnly={exchanges.length === 1}
                  isLast={index === exchanges.length - 1}
                  threads={threadsOf(exchange)}
                  movedTo={threadOfQuestion(exchange)}
                  onAsk={send}
                />
              ))}
            </ol>
          </div>
          <div className="pointer-events-none absolute inset-x-0 bottom-0">
            <div className="pointer-events-auto mx-auto w-full max-w-3xl px-4 pb-4">
              {composer}
              <p className="mt-2 text-center text-xs text-dim">Sparky can be wrong. Check the sources it links.</p>
            </div>
          </div>
        </main>
      )}
    </ChatFrame>
  );
};

/** The way back from a thread, in the bar. */
const BackToHome = () => (
  <Link
    to="/chat"
    aria-label="Back to home"
    className="inline-flex h-8 items-center gap-1.5 rounded-full px-2.5 text-sm text-dim transition-colors hover:bg-sunk/70 hover:text-fg"
  >
    <ArrowLeft className="size-4" />
    <span className="hidden sm:inline">Home</span>
    <span aria-hidden className="text-edge">
      /
    </span>
    <span>Thread</span>
  </Link>
);

/** The message a new thread starts from. */
const Quote = ({ text }: { text: string }) => (
  <blockquote aria-label="Thread of" className="mx-auto mt-28 w-full max-w-3xl px-4">
    <p className="glass line-clamp-4 rounded-2xl px-4 py-3 text-sm text-dim">{text}</p>
  </blockquote>
);

export default Chat;
