import { AnimatePresence, motion } from "motion/react";
import { useEffect } from "react";
import { useStill } from "../../app/motion";
import { splitChoices } from "../../chat/choices";
import type { Line, LiveState } from "../../chat/lines";
import { parseStep } from "../../chat/step";
import { useSmoothText } from "../../chat/useSmoothText";
import AssistantRow from "./AssistantRow";
import Markdown from "./Markdown";

/** A soft landing for text that swaps in place. */
const SWAP_EASE = [0.22, 1, 0.36, 1] as const;

/**
 * What the running turn shows: Sparky at work and one status line that changes in place as the engine
 * reports each step, then the draft as it streams in. A draft the engine withdrew stays, dimmed, above
 * the status line until the next draft takes its place.
 */
const Running = ({ live, onDraftShown, fly = false }: { live: LiveState; onDraftShown: (text: string) => void; fly?: boolean }) => {
  const { lines, draft, held } = live;
  const still = useStill();
  const { text } = useSmoothText(draft, { off: still });
  useEffect(() => onDraftShown(text), [text, onDraftShown]);
  return (
    <AssistantRow mood={draft ? "idle" : "thinking"} fly={fly} enter={!fly}>
      <div aria-live="polite" aria-label="Progress">
        {!draft && held && <HeldDraft text={held} />}
        {draft ? <Markdown text={splitChoices(text).text} streaming /> : <StatusLine text={newestStep(lines)} />}
      </div>
    </AssistantRow>
  );
};

const HeldDraft = ({ text }: { text: string }) => (
  <motion.div initial={false} animate={{ opacity: 0.45 }} transition={{ duration: 0.4, ease: SWAP_EASE }} aria-hidden className="mb-2">
    <Markdown text={splitChoices(text).text} />
  </motion.div>
);

const StatusLine = ({ text }: { text: string }) => {
  const still = useStill();
  return (
    <div className="relative h-6 overflow-hidden text-sm">
      <AnimatePresence initial={false} mode="popLayout">
        <motion.p
          key={text}
          initial={still ? false : { opacity: 0, y: 10, filter: "blur(4px)" }}
          animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
          exit={still ? undefined : { opacity: 0, y: -10, filter: "blur(4px)" }}
          transition={{ duration: 0.32, ease: SWAP_EASE }}
          title={text}
          className="shimmer truncate leading-6"
        >
          {text}
        </motion.p>
      </AnimatePresence>
    </div>
  );
};

// discord shows all the steps as a list. here we only show the newest one and swap it in place,
// it is calmer to look at.
/** The words of the newest progress line, with its mark and any code ticks taken off. */
const newestStep = (lines: Line[]) => {
  const newest = lines[lines.length - 1];
  if (!newest) return "Thinking";
  return parseStep(newest.text).text.replace(/`/g, "") || "Thinking";
};

export default Running;
