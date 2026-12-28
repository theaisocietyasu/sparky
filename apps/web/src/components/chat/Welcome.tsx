import { BookOpen, CalendarClock, type LucideIcon, Sparkles, Users } from "lucide-react";
import { motion } from "motion/react";
import type { ReactNode } from "react";
import { arrive, settled, spring, useStill } from "../../app/motion";
import { useMe } from "../../app/useMe";
import Sparky from "../sparky/Sparky";

const SUGGESTIONS: { text: string; icon: LucideIcon }[] = [
  { text: "What is due this week?", icon: CalendarClock },
  { text: "When is Hayden Library open today?", icon: BookOpen },
  { text: "Find AI clubs I could join", icon: Users },
  { text: "What do you remember about me?", icon: Sparkles },
];

/** What a chat with nothing in it shows: Sparky, a greeting, the message box, and questions to tap. */
const Welcome = ({ composer, onAsk }: { composer: ReactNode; onAsk: (question: string) => void }) => {
  const { me } = useMe();
  const still = useStill();
  const [firstName] = me.name.split(" ");
  return (
    <main className="flex flex-1 flex-col items-center justify-center overflow-y-auto px-4 pb-16 pt-20">
      <motion.div initial={arrive(still)} animate={settled} transition={spring.soft} className="w-full max-w-2xl">
        <motion.div
          layoutId="sparky-hero"
          initial={still ? false : { opacity: 0, scale: 0.9, y: 10 }}
          animate={{ opacity: 1, scale: 1, y: 0 }}
          transition={{ type: "spring", stiffness: 160, damping: 18, delay: 0.05 }}
          className="mx-auto w-fit"
        >
          <Sparky watch className="h-28 w-auto drop-shadow-[0_12px_24px_rgb(120_28_53/0.25)]" />
        </motion.div>
        <motion.h1
          initial={arrive(still, { y: 14 })}
          animate={settled}
          transition={{ ...spring.soft, delay: 0.08 }}
          className="mt-6 text-center text-3xl font-semibold tracking-tight sm:text-4xl"
        >
          {greetingAt(new Date().getHours())}, {firstName}
        </motion.h1>
        <motion.p
          initial={arrive(still, { y: 10 })}
          animate={settled}
          transition={{ ...spring.soft, delay: 0.14 }}
          className="mt-2 text-center text-[15px] text-dim"
        >
          What is on your plate today?
        </motion.p>
        <div className="mt-8">{composer}</div>
        <ul aria-label="Suggestions" className="mt-4 grid grid-cols-1 gap-2 sm:grid-cols-2">
          {SUGGESTIONS.map(({ text, icon: Icon }, index) => (
            <motion.li
              key={text}
              initial={arrive(still, { y: 12 })}
              animate={settled}
              transition={{ ...spring.soft, delay: 0.22 + index * 0.05 }}
            >
              <motion.button
                type="button"
                onClick={() => onAsk(text)}
                whileHover={still ? undefined : { y: -2 }}
                whileTap={still ? undefined : { scale: 0.97 }}
                transition={spring.snap}
                className="glass group flex h-12 w-full items-center gap-3 rounded-2xl px-4 text-left text-sm text-dim transition-colors hover:text-fg"
              >
                <Icon className="size-4 shrink-0 text-accent transition-transform group-hover:scale-110" />
                <span className="truncate">{text}</span>
              </motion.button>
            </motion.li>
          ))}
        </ul>
      </motion.div>
    </main>
  );
};

/** A greeting for the hour of the day. */
const greetingAt = (hour: number) => {
  if (hour < 5) return "Up late";
  if (hour < 12) return "Good morning";
  if (hour < 17) return "Good afternoon";
  return "Good evening";
};

export default Welcome;
