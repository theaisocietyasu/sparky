import { motion } from "motion/react";
import type { ReactNode } from "react";
import { arrive, settled, spring, useStill } from "../../app/motion";
import Sparky, { type Mood } from "../sparky/Sparky";

/** An assistant turn: Sparky and its content. With fly set, Sparky flies in from the empty page. */
const AssistantRow = ({ mood, fly, enter = false, children }: { mood?: Mood; fly?: boolean; enter?: boolean; children: ReactNode }) => {
  const still = useStill();
  return (
    <motion.div initial={enter ? arrive(still, { y: 10 }) : false} animate={settled} transition={spring.soft} className="flex gap-4">
      <Avatar mood={mood} fly={fly} />
      <div className="min-w-0 flex-1 pt-1">{children}</div>
    </motion.div>
  );
};

/**
 * Sparky beside each answer, no badge behind it: it drifts while it rests, loops about while the turn runs,
 * hops when the answer lands and droops on a failure.
 */
const Avatar = ({ mood = "idle", fly = false }: { mood?: Mood; fly?: boolean }) => (
  <motion.span layoutId={fly ? "sparky-hero" : undefined} aria-hidden className="grid size-9 shrink-0 place-items-center">
    <span data-mood={mood} className="sparky-float">
      <Sparky mood={mood} className="h-8 w-auto drop-shadow-[0_6px_10px_rgb(120_28_53/0.28)]" />
    </span>
  </motion.span>
);

export default AssistantRow;
