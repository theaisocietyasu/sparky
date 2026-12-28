import { MessageSquareText, ShieldCheck } from "lucide-react";
import { motion, useReducedMotion } from "motion/react";
import type { ReactNode } from "react";
import { splitChoices } from "../../chat/choices";
import type { Answer } from "../../chat/types";
import { useSmoothText } from "../../chat/useSmoothText";
import { host, isWeb } from "../../chat/links";
import Sparky, { type Mood } from "../sparky/Sparky";
import { useHopWhen } from "../sparky/cue";
import Markdown, { CopyButton } from "./Markdown";
import { NoticeTag, NoticeThumbs } from "./Notice";
import { arrive, settled, spring } from "../../app/motion";

/**
 * Sparky beside each answer, no badge behind it: it drifts while it rests, loops about while the turn runs,
 * hops when the answer lands and droops on a failure.
 */
export const Avatar = ({ mood = "idle", fly = false }: { mood?: Mood; fly?: boolean }) => (
  <motion.span layoutId={fly ? "sparky-hero" : undefined} aria-hidden className="grid size-9 shrink-0 place-items-center">
    <span data-mood={mood} className="sparky-float">
      <Sparky mood={mood} className="h-8 w-auto drop-shadow-[0_6px_10px_rgb(120_28_53/0.28)]" />
    </span>
  </motion.span>
);

/** An assistant turn: the avatar and its content. With fly set, the avatar flies in from the empty page. */
export const AssistantRow = ({ mood, fly, enter = false, children }: { mood?: Mood; fly?: boolean; enter?: boolean; children: ReactNode }) => {
  const still = useReducedMotion() ?? false;
  return (
    <motion.div initial={enter ? arrive(still, { y: 10 }) : false} animate={settled} transition={spring.soft} className="flex gap-4">
      <Avatar mood={mood} fly={fly} />
      <div className="min-w-0 flex-1 pt-1">{children}</div>
    </motion.div>
  );
};

/** What hangs off one message: open its threads, or start one. */
export type Threads = { count: number; onOpen?: () => void; onStart: () => void };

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
  const still = useReducedMotion() ?? false;
  // choices, sources and buttons wait until the text is done. otherwise they jump around under
  // the text while it grows.
  const { text, done } = useSmoothText(answer.text, { from: revealFrom ?? 0, off: revealFrom === undefined || still });
  const shown = splitChoices(text).text;
  const { choices } = splitChoices(answer.text);
  const sources = answer.citations ?? [];
  const animate = revealFrom !== undefined && !still;
  const mood = useHopWhen(animate && done);
  return (
    <AssistantRow mood={mood}>
      {answer.notice && <NoticeTag notice={answer.notice} />}
      <Markdown text={shown} streaming={!done} fadeFrom={revealFrom ?? 0} />
      {done && onChoose && choices.length > 0 && (
        <ul aria-label="Choices" className="mt-3 flex flex-wrap gap-2">
          {choices.map((c, i) => (
            <motion.li
              key={c}
              initial={animate ? { opacity: 0, y: 6 } : false}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.25, ease: "easeOut", delay: i * 0.05 }}
            >
              <button
                type="button"
                disabled={busy}
                onClick={() => onChoose(c)}
                className="glass h-9 rounded-full px-3.5 text-sm font-medium transition hover:-translate-y-px hover:text-accent disabled:opacity-50"
              >
                {c}
              </button>
            </motion.li>
          ))}
        </ul>
      )}
      {done && <Extras answer={answer} onConfirm={onConfirm} busy={busy} sources={sources} animate={animate} threads={threads} />}
    </AssistantRow>
  );
};

const Extras = ({
  answer,
  onConfirm,
  busy,
  sources,
  animate,
  threads,
}: {
  answer: Answer;
  onConfirm: (approve: boolean) => void;
  busy: boolean;
  sources: NonNullable<Answer["citations"]>;
  animate: boolean;
  threads?: Threads;
}) => {
  return (
    <motion.div initial={animate ? { opacity: 0, y: 4 } : false} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.25, ease: "easeOut" }}>
      {answer.confirmation && (
        <div className="glass mt-4 rounded-2xl p-4">
          <p className="flex items-center gap-2 text-sm font-medium">
            <ShieldCheck className="size-4 text-accent" />
            {answer.confirmation.summary}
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
      )}
      {sources.length > 0 && (
        <ol aria-label="Sources" className="mt-4 flex flex-wrap gap-2">
          {sources.map((s, i) => {
            const body = (
              <>
                <span className="grid size-4 place-items-center rounded bg-sunk text-[10px] font-semibold text-dim">{i + 1}</span>
                <span className="max-w-56 truncate">{s.title}</span>
                {isWeb(s.url) && <span className="text-dim">{host(s.url)}</span>}
              </>
            );
            const chip = "glass inline-flex h-8 items-center gap-2 rounded-lg px-2.5 text-xs";
            return (
              <li key={`${s.key}-${i}`}>
                {isWeb(s.url) ? (
                  <a href={s.url} target="_blank" rel="noreferrer" className={`${chip} hover:border-dim`}>
                    {body}
                  </a>
                ) : (
                  <span className={chip}>{body}</span>
                )}
              </li>
            );
          })}
        </ol>
      )}
      <div className="mt-2 flex flex-wrap items-center gap-1">
        <CopyButton text={splitChoices(answer.text).text} label="Copy answer" />
        {threads && (
          <button
            type="button"
            onClick={threads.count > 0 && threads.onOpen ? threads.onOpen : threads.onStart}
            className="inline-flex h-7 items-center gap-1.5 rounded-md px-2 text-xs text-dim hover:bg-sunk hover:text-fg"
          >
            <MessageSquareText className="size-3.5" />
            {threads.count === 0 ? "Thread" : threads.count === 1 ? "1 thread" : `${threads.count} threads`}
          </button>
        )}
        {answer.notice && <NoticeThumbs notice={answer.notice} />}
      </div>
    </motion.div>
  );
};

export default Reply;
