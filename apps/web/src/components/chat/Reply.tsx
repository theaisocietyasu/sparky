import { MessageSquareText, ShieldCheck } from "lucide-react";
import { motion } from "motion/react";
import { useStill } from "../../app/motion";
import { splitChoices } from "../../chat/choices";
import { hostOf, isWebLink } from "../../chat/links";
import type { Answer, Citation } from "../../chat/types";
import { useSmoothText } from "../../chat/useSmoothText";
import { useHopWhen } from "../sparky/cue";
import AssistantRow from "./AssistantRow";
import CopyButton from "./CopyButton";
import Markdown from "./Markdown";
import { NoticeTag, NoticeThumbs } from "./Notice";

/** What hangs off one message: open its threads, or start one. */
export type Threads = { count: number; onOpen?: () => void; onStart: () => void };

const FADE_IN = { duration: 0.25, ease: "easeOut" } as const;

/**
 * One answer: its text, its sources, approval buttons when it asks, and choices to tap when it
 * asked a question and onChoose is set. A message Sparky sent on its own carries a tag and thumbs.
 * With revealFrom set, the text types out from that character and the rest fades in after it.
 */
const Reply = ({
  answer,
  onConfirm,
  onChoose,
  busy,
  revealFrom,
  threads,
}: {
  answer: Answer;
  onConfirm: (approve: boolean) => void;
  onChoose?: (choice: string) => void;
  busy: boolean;
  revealFrom?: number;
  threads?: Threads;
}) => {
  const still = useStill();
  const animate = revealFrom !== undefined && !still;
  const { text, done } = useSmoothText(answer.text, { from: revealFrom ?? 0, off: !animate });
  const mood = useHopWhen(animate && done);
  const { text: prose, choices } = splitChoices(answer.text);
  return (
    <AssistantRow mood={mood}>
      {answer.notice && <NoticeTag notice={answer.notice} />}
      <Markdown text={splitChoices(text).text} streaming={!done} fadeFrom={revealFrom ?? 0} />
      {/* choices, sources and buttons wait until the text is done. otherwise they jump around under
          the text while it grows. */}
      {done && onChoose && choices.length > 0 && <Choices choices={choices} onChoose={onChoose} busy={busy} animate={animate} />}
      {done && (
        <motion.div initial={animate ? { opacity: 0, y: 4 } : false} animate={{ opacity: 1, y: 0 }} transition={FADE_IN}>
          {answer.confirmation && <Approval summary={answer.confirmation.summary} onConfirm={onConfirm} busy={busy} />}
          <Sources citations={answer.citations ?? []} />
          <div className="mt-2 flex flex-wrap items-center gap-1">
            <CopyButton text={prose} label="Copy answer" />
            {threads && <ThreadButton threads={threads} />}
            {answer.notice && <NoticeThumbs notice={answer.notice} />}
          </div>
        </motion.div>
      )}
    </AssistantRow>
  );
};

/** The answers Sparky offers to its own question. */
const Choices = ({
  choices,
  onChoose,
  busy,
  animate,
}: {
  choices: string[];
  onChoose: (choice: string) => void;
  busy: boolean;
  animate: boolean;
}) => (
  <ul aria-label="Choices" className="mt-3 flex flex-wrap gap-2">
    {choices.map((choice, index) => (
      <motion.li
        key={choice}
        initial={animate ? { opacity: 0, y: 6 } : false}
        animate={{ opacity: 1, y: 0 }}
        transition={{ ...FADE_IN, delay: index * 0.05 }}
      >
        <button
          type="button"
          disabled={busy}
          onClick={() => onChoose(choice)}
          className="glass h-9 rounded-full px-3.5 text-sm font-medium transition hover:-translate-y-px hover:text-accent disabled:opacity-50"
        >
          {choice}
        </button>
      </motion.li>
    ))}
  </ul>
);

/** An action Sparky holds until the student says yes. */
const Approval = ({ summary, onConfirm, busy }: { summary: string; onConfirm: (approve: boolean) => void; busy: boolean }) => (
  <div className="glass mt-4 rounded-2xl p-4">
    <p className="flex items-center gap-2 text-sm font-medium">
      <ShieldCheck className="size-4 text-accent" />
      {summary}
    </p>
    <div className="mt-3 flex gap-2">
      <button
        type="button"
        disabled={busy}
        onClick={() => onConfirm(true)}
        className="h-9 rounded-lg bg-fg px-4 text-sm font-medium text-canvas hover:opacity-90 disabled:opacity-50"
      >
        Approve
      </button>
      <button
        type="button"
        disabled={busy}
        onClick={() => onConfirm(false)}
        className="h-9 rounded-lg border border-edge px-4 text-sm hover:bg-sunk disabled:opacity-50"
      >
        Cancel
      </button>
    </div>
  </div>
);

/** The pages the answer rests on, numbered as chips. */
const Sources = ({ citations }: { citations: Citation[] }) =>
  citations.length > 0 && (
    <ol aria-label="Sources" className="mt-4 flex flex-wrap gap-2">
      {citations.map((citation, index) => (
        <li key={`${citation.key}-${index}`}>
          <Source citation={citation} number={index + 1} />
        </li>
      ))}
    </ol>
  );

const CHIP = "glass inline-flex h-8 items-center gap-2 rounded-lg px-2.5 text-xs";

const Source = ({ citation: { title, url }, number }: { citation: Citation; number: number }) => {
  const label = (
    <>
      <span className="grid size-4 place-items-center rounded bg-sunk text-[10px] font-semibold text-dim">{number}</span>
      <span className="max-w-56 truncate">{title}</span>
    </>
  );
  if (!isWebLink(url)) return <span className={CHIP}>{label}</span>;
  return (
    <a href={url} target="_blank" rel="noreferrer" className={`${CHIP} hover:border-dim`}>
      {label}
      <span className="text-dim">{hostOf(url)}</span>
    </a>
  );
};

/** Opens the thread of a message, or starts the first one. */
const ThreadButton = ({ threads: { count, onOpen, onStart } }: { threads: Threads }) => (
  <button
    type="button"
    onClick={onOpen ?? onStart}
    className="inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-xs text-dim hover:bg-sunk hover:text-fg"
  >
    <MessageSquareText className="size-3.5" />
    {threadLabel(count)}
  </button>
);

const threadLabel = (count: number) => {
  if (count === 0) return "Thread";
  return count === 1 ? "1 thread" : `${count} threads`;
};

export default Reply;
