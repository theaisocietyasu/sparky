import { List, type LucideIcon, Network } from "lucide-react";
import { useState } from "react";
import { fetchMemories, forgetMemory } from "../../../account/client";
import { useLoad } from "../../../engine/useLoad";
import { Empty, ErrorLine, Loading, Section } from "../ui";
import MemoryList from "./MemoryList";
import MemoryMap from "./MemoryMap";
import { useSavedView, type View } from "./useSavedView";

const VIEWS: { view: View; label: string; icon: LucideIcon }[] = [
  { view: "map", label: "Map", icon: Network },
  { view: "list", label: "List", icon: List },
];

/** Settings, Memories: what Sparky remembers about the student, with forget per item and for all. */
const Memories = () => {
  const { data: memories, error, reload, setError } = useLoad(fetchMemories, "Could not load your memories.");
  const [view, chooseView] = useSavedView();
  const hasMemories = Boolean(memories?.length);

  const forget = async (number: number | null) => {
    try {
      await forgetMemory(number);
    } catch {
      setError("Could not forget that.");
    }
    reload();
  };

  const actions = hasMemories && (
    <div className="flex gap-2">
      <ViewPicker view={view} onChoose={chooseView} />
      <ForgetAll count={memories?.length ?? 0} onForget={() => forget(null)} />
    </div>
  );

  return (
    <Section title="Memories" hint="What Sparky remembers about you. The same list as /memories in Discord." actions={actions}>
      <ErrorLine text={error} />
      {!memories && !error && <Loading className="h-16 rounded-xl" blocks={3} />}
      {memories?.length === 0 && (
        <Empty title="Sparky remembers nothing about you" hint="Tell it in a chat, for example: remember that I study at Tempe." />
      )}
      {memories && hasMemories && view === "map" && <MemoryMap memories={memories} onForget={forget} />}
      {memories && hasMemories && view === "list" && <MemoryList memories={memories} onForget={forget} />}
    </Section>
  );
};

const ViewPicker = ({ view: current, onChoose }: { view: View; onChoose: (view: View) => void }) => (
  <div role="group" aria-label="View" className="flex h-9 rounded-lg border border-edge p-0.5">
    {VIEWS.map(({ view, label, icon: Icon }) => (
      <button
        key={view}
        type="button"
        onClick={() => onChoose(view)}
        aria-pressed={view === current}
        className={`flex items-center gap-1.5 rounded-md px-2.5 text-sm ${view === current ? "bg-sunk font-medium" : "text-dim hover:text-fg"}`}
      >
        <Icon className="size-4" />
        {label}
      </button>
    ))}
  </div>
);

/** Forgets everything, but only after a second press. */
const ForgetAll = ({ count, onForget }: { count: number; onForget: () => void }) => {
  const [isAsking, setIsAsking] = useState(false);
  const quiet = "h-9 rounded-lg border border-edge px-3 text-sm hover:bg-sunk";
  if (!isAsking) {
    return (
      <button type="button" onClick={() => setIsAsking(true)} className={quiet}>
        Forget all
      </button>
    );
  }
  const confirm = () => {
    setIsAsking(false);
    onForget();
  };
  return (
    <>
      <button type="button" onClick={() => setIsAsking(false)} className={quiet}>
        Keep them
      </button>
      <button type="button" onClick={confirm} className="h-9 rounded-lg bg-bad px-3 text-sm font-medium text-white hover:opacity-90">
        Forget all {count}
      </button>
    </>
  );
};

export default Memories;
