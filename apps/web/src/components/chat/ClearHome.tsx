import { Check, Eraser } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import { useEffect, useState } from "react";
import { spring, useStill } from "../../app/motion";

/** How long the button waits for the second press. */
const ASK_MS = 3000;

/** Clears the home chat: the first press asks, a second press within a few seconds clears it. */
const ClearHome = ({ onClear, disabled }: { onClear: () => void; disabled?: boolean }) => {
  const [isAsking, setIsAsking] = useState(false);
  const still = useStill();

  useEffect(() => {
    if (!isAsking) return;
    const timer = window.setTimeout(() => setIsAsking(false), ASK_MS);
    return () => window.clearTimeout(timer);
  }, [isAsking]);

  const onPress = () => {
    setIsAsking(!isAsking);
    if (isAsking) onClear();
  };

  return (
    <motion.button
      type="button"
      layout={!still}
      disabled={disabled}
      onClick={onPress}
      aria-label={isAsking ? "Confirm clear home chat" : "Clear home chat"}
      whileTap={still ? undefined : { scale: 0.95 }}
      transition={spring.snap}
      className={`inline-flex h-9 items-center gap-2 overflow-hidden rounded-full px-3 text-sm transition-colors disabled:opacity-40 ${
        isAsking ? "bg-bad/10 text-bad" : "text-dim hover:bg-sunk/70 hover:text-fg"
      }`}
    >
      <AnimatePresence initial={false} mode="popLayout">
        <motion.span
          key={isAsking ? "ask" : "idle"}
          initial={still ? false : { opacity: 0, y: 8, filter: "blur(4px)" }}
          animate={{ opacity: 1, y: 0, filter: "blur(0px)" }}
          exit={still ? undefined : { opacity: 0, y: -8, filter: "blur(4px)" }}
          transition={spring.snap}
          className="inline-flex items-center gap-2"
        >
          {isAsking ? <Check className="size-4" /> : <Eraser className="size-4" />}
          <span className={isAsking ? "" : "hidden sm:inline"}>{isAsking ? "Clear?" : "Clear"}</span>
        </motion.span>
      </AnimatePresence>
    </motion.button>
  );
};

export default ClearHome;
