import { AnimatePresence, motion } from "motion/react";
import type { Memory } from "../../../account/types";
import { useStill } from "../../../app/motion";
import ForgetButton from "./ForgetButton";

/** The memories as one numbered list, in recall order. */
const MemoryList = ({ memories, onForget }: { memories: Memory[]; onForget: (number: number) => void }) => {
  const still = useStill();
  return (
    <ol aria-label="Memories" className="mt-8 divide-y divide-edge overflow-hidden glass rounded-2xl">
      <AnimatePresence initial={false}>
        {memories.map((memory) => (
          <motion.li
            key={memory.id}
            layout={!still}
            exit={still ? undefined : { opacity: 0, height: 0 }}
            transition={{ duration: 0.2 }}
            className="group flex items-start gap-4 px-4 py-3.5"
          >
            <span className="mt-0.5 w-5 shrink-0 text-sm tabular-nums text-dim">{memory.number}</span>
            <div className="min-w-0 flex-1">
              <p className="text-[15px]">{memory.text}</p>
              <p className="mt-1 flex flex-wrap items-center gap-2 text-xs text-dim">
                <span className="rounded-md bg-sunk px-1.5 py-0.5 font-medium">{memory.kind}</span>
                <span>{memory.created_at}</span>
                {memory.due && <span className="text-warn">due {memory.due}</span>}
              </p>
            </div>
            <ForgetButton number={memory.number} onForget={onForget} />
          </motion.li>
        ))}
      </AnimatePresence>
    </ol>
  );
};

export default MemoryList;
