import { CalendarClock, type LucideIcon, SlidersHorizontal, UserRound } from "lucide-react";
import { AnimatePresence, motion } from "motion/react";
import type { Memory } from "../../../account/types";
import { useStill } from "../../../app/motion";
import ForgetButton from "./ForgetButton";

type Kind = { label: string; icon: LucideIcon; tone: string };

/** The kinds the engine keeps, in the order the map shows them. */
const KINDS: Record<string, Kind> = {
  fact: { label: "Facts", icon: UserRound, tone: "border-accent/40 bg-accent/10 text-accent" },
  preference: { label: "Preferences", icon: SlidersHorizontal, tone: "border-good/40 bg-good/10 text-good" },
  task: { label: "Tasks", icon: CalendarClock, tone: "border-warn/40 bg-warn/10 text-warn" },
};

type MapProps = { memories: Memory[]; onForget: (number: number) => void };

/** The memories as a tree: the student, one branch per kind, one leaf per memory. */
const MemoryMap = ({ memories, onForget }: MapProps) => (
  <div className="mt-8 overflow-x-auto pb-2">
    <div className="flex min-w-max items-center">
      <div className="grid size-10 shrink-0 sm:size-12 place-items-center rounded-full bg-accent text-sm font-semibold text-accent-fg">You</div>
      <ul className="tree" aria-label="Memory map">
        {groupByKind(memories).map(([kind, group]) => (
          <Branch key={kind} kind={kind} memories={group} onForget={onForget} />
        ))}
      </ul>
    </div>
  </div>
);

const Branch = ({ kind, memories, onForget }: MapProps & { kind: string }) => {
  const still = useStill();
  const { label, icon: Icon, tone } = KINDS[kind] ?? { label: kind, icon: UserRound, tone: "border-edge bg-sunk text-dim" };
  return (
    <li>
      <div title={label} className={`flex shrink-0 items-center gap-1.5 rounded-full border px-2.5 py-1.5 text-sm font-medium sm:min-w-36 sm:px-3 ${tone}`}>
        <Icon className="size-4" />
        <span className="hidden sm:inline">{label}</span>
        <span className="tabular-nums opacity-70">{memories.length}</span>
      </div>
      <ul className="tree" aria-label={label}>
        <AnimatePresence initial={false}>
          {memories.map((memory) => (
            <motion.li key={memory.id} layout={!still} exit={still ? undefined : { opacity: 0 }} transition={{ duration: 0.2 }}>
              <Leaf memory={memory} onForget={onForget} />
            </motion.li>
          ))}
        </AnimatePresence>
      </ul>
    </li>
  );
};

const Leaf = ({ memory, onForget }: { memory: Memory; onForget: (number: number) => void }) => (
  <div className="group flex w-48 items-start gap-2 rounded-xl border border-edge bg-raised px-3 py-2 sm:w-80">
    <div className="min-w-0 flex-1">
      <p className="text-sm">{memory.text}</p>
      <p className="mt-1 flex flex-wrap gap-2 text-xs text-dim">
        <span className="tabular-nums">#{memory.number}</span>
        <span>{memory.created_at}</span>
        {memory.due && <span className="text-warn">due {memory.due}</span>}
      </p>
    </div>
    <ForgetButton number={memory.number} onForget={onForget} />
  </div>
);

/** Memories by kind: the known kinds first in a fixed order, then the rest. */
const groupByKind = (memories: Memory[]): [string, Memory[]][] => {
  const groups = new Map<string, Memory[]>(Object.keys(KINDS).map((kind) => [kind, []]));
  for (const memory of memories) {
    const group = groups.get(memory.kind) ?? [];
    groups.set(memory.kind, [...group, memory]);
  }
  return [...groups].filter(([, group]) => group.length > 0);
};

export default MemoryMap;
