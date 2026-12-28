import { ChevronRight, FileText, MessageSquareText, RotateCcw } from "lucide-react";
import { motion } from "motion/react";
import { Link } from "react-router-dom";
import { arrive, EASE, settled, spring, useStill } from "../../app/motion";
import type { Exchange } from "../../chat/exchanges";
import type { ChatSummary } from "../../chat/types";
import type { useTurn } from "../../chat/useTurn";
import AssistantRow from "./AssistantRow";
import Reply, { type Threads } from "./Reply";
import Running from "./Running";

// a tap on approve or cancel shows up in the chat like a normal question. but its not one we can
// just send again, so those two never get a retry button.
const NOT_RESENDABLE = new Set(["Approve", "Cancel"]);

/** One exchange: the question, then the answer, the error, or the turn that still runs. */
const ExchangeRow = ({
  exchange,
  turn,
  isOnly,
  isLast,
  threads,
  movedTo,
  onAsk,
}: {
  exchange: Exchange;
  turn: ReturnType<typeof useTurn>;
  isOnly: boolean;
  isLast: boolean;
  threads?: Threads;
  /** The thread this question was moved into. */
  movedTo?: ChatSummary;
  onAsk: (question: string) => void;
}) => {
  const still = useStill();
  const { question, answer, error } = exchange;
  const isRunning = !answer && !error && turn.isBusy && exchange.id === turn.liveId;
  const canRetry = !turn.isBusy && Boolean(question) && !NOT_RESENDABLE.has(question);
  return (
    <motion.li
      initial={still ? false : { opacity: 0, filter: "blur(6px)" }}
      animate={{ opacity: 1, filter: "blur(0px)" }}
      transition={{ duration: 0.35, ease: EASE }}
      className="flex flex-col gap-6"
    >
      <motion.div
        initial={arrive(still, { y: 14, scale: 0.94 })}
        animate={settled}
        transition={spring.soft}
        style={{ originX: 1, originY: 1 }}
        className="flex max-w-[85%] flex-col items-end gap-2 self-end"
      >
        <SentFiles names={exchange.files ?? []} />
        {question && (
          <p className="whitespace-pre-wrap rounded-3xl rounded-br-lg bg-shu px-4 py-2.5 text-[15px] leading-6 text-white shadow-[0_8px_24px_-12px_rgb(120_28_53/0.6)]">
            {question}
          </p>
        )}
        {movedTo && <MovedTo thread={movedTo} />}
      </motion.div>
      {answer && (
        <Reply
          answer={answer}
          busy={turn.isBusy}
          revealFrom={exchange.revealFrom}
          onConfirm={(approve) => turn.confirm(exchange, approve)}
          onChoose={isLast ? onAsk : undefined}
          threads={threads}
        />
      )}
      {error && <Failure text={error} onRetry={canRetry ? () => onAsk(question) : undefined} />}
      {isRunning && <Running live={turn.live} onDraftShown={turn.onDraftShown} fly={isOnly} />}
    </motion.li>
  );
};

const SentFiles = ({ names }: { names: string[] }) =>
  names.length > 0 && (
    <ul aria-label="Files sent" className="flex flex-wrap justify-end gap-2">
      {names.map((name, index) => (
        <li key={`${name}-${index}`} className="glass flex h-8 max-w-full items-center gap-1.5 rounded-lg px-2.5 text-sm">
          <FileText className="size-4 shrink-0 text-dim" />
          <span className="truncate">{name}</span>
        </li>
      ))}
    </ul>
  );

/** The link under a home question to the thread it was answered in. */
const MovedTo = ({ thread }: { thread: ChatSummary }) => (
  <Link
    to={`/chat/${thread.id}`}
    className="glass inline-flex h-8 max-w-full items-center gap-1.5 rounded-full px-3 text-xs text-dim transition-colors hover:text-fg"
  >
    <MessageSquareText className="size-3.5 shrink-0" />
    <span className="truncate">Thread: {thread.title}</span>
    <ChevronRight className="size-3.5 shrink-0" />
  </Link>
);

const Failure = ({ text, onRetry }: { text: string; onRetry?: () => void }) => (
  <AssistantRow mood="sad" enter>
    <div className="flex flex-wrap items-center gap-3">
      <p role="alert" className="text-sm text-bad">
        {text}
      </p>
      {onRetry && (
        <button
          type="button"
          onClick={onRetry}
          className="inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-xs text-dim hover:bg-sunk hover:text-fg"
        >
          <RotateCcw className="size-3.5" />
          Try again
        </button>
      )}
    </div>
  </AssistantRow>
);

export default ExchangeRow;
